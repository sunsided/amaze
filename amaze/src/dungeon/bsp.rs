//! Binary space partitioning dungeons.

use super::rooms_and_mazes::flood;
use super::{DungeonGenerationStep, DungeonGenerationVisitor, DungeonGrid, TileType};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use crate::grid_rect::GridRect;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

#[cfg(test)]
mod tests;

/// A BSP dungeon (RogueBasin): split the map in two again and again, put a room in every
/// leaf, then join the two halves of every split with an L-shaped corridor between their
/// closest rooms, bottom-up. A final pass removes corridor dead ends.
///
/// # Examples
///
/// ```
/// use amaze::dungeon::BspDungeon;
///
/// let dungeon = BspDungeon::new(3).generate(60, 40);
/// assert!(dungeon.floor_count() > 0);
/// assert!(dungeon.exit().is_some());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BspDungeon {
    /// Seed of the random number generator.
    seed: u64,
    /// Smallest side of a leaf, in tiles; leaves smaller than twice this stop splitting.
    min_leaf: usize,
    /// Smallest room side, in tiles. Below `min_leaf - 1`.
    min_room: usize,
}

/// A room and the corridors added while joining, in tiles.
#[derive(Debug, Default)]
struct Layout {
    /// Rooms, one per leaf.
    rooms: Vec<GridRect>,
    /// Corridor segments, each one tile wide.
    corridors: Vec<GridRect>,
}

impl BspDungeon {
    /// Creates a generator with leaves of at least 8 tiles and rooms of at least 3 that
    /// always produces the same dungeon for the same seed.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            min_leaf: 8,
            min_room: 3,
        }
    }

    /// Creates a generator with a random seed.
    #[must_use]
    pub fn new_random() -> Self {
        Self::new(rand::random())
    }

    /// Sets the smallest leaf and room sides, in tiles.
    ///
    /// # Panics
    ///
    /// Panics unless `0 < min_room` and `min_room + 2 <= min_leaf`, which leaves a wall
    /// around every room.
    #[must_use]
    pub const fn with_sizes(mut self, min_leaf: usize, min_room: usize) -> Self {
        assert!(
            min_room > 0 && min_room + 2 <= min_leaf,
            "rooms need a wall inside their leaf"
        );
        self.min_leaf = min_leaf;
        self.min_room = min_room;
        self
    }

    /// Generates a dungeon `width` × `height` tiles large.
    #[must_use]
    pub fn generate(&self, width: usize, height: usize) -> DungeonGrid {
        self.generate_with(width, height, &mut ())
    }

    /// Generates a dungeon and reports its rooms, then the corridor floors that survive
    /// dead-end removal (flooding out from the first room), walls, exit and completion to
    /// `visitor`; replaying the steps rebuilds the returned grid.
    ///
    /// A map too small to split (both inner sides below twice the smallest leaf) holds one
    /// room in its only leaf, and a square leaf gives the same room for every seed.
    pub fn generate_with<V: DungeonGenerationVisitor>(
        &self,
        width: usize,
        height: usize,
        visitor: &mut V,
    ) -> DungeonGrid {
        let mut rng = StdRng::seed_from_u64(self.seed);
        let mut dungeon = DungeonGrid::new(width, height);
        let mut layout = Layout::default();
        if width > 2 && height > 2 {
            let area = GridRect::new(GridCoord2D::new(1, 1), width - 2, height - 2);
            self.partition(area, &mut rng, &mut layout);
        }

        for &rect in layout.rooms.iter().chain(&layout.corridors) {
            fill(&mut dungeon, rect);
        }

        remove_dead_ends(&mut dungeon, &layout.rooms);
        report_floors(&dungeon, &layout.rooms, visitor);
        finish(&mut dungeon, &layout.rooms, visitor);

        dungeon
    }

    /// Splits `area` until its leaves are small, places a room in each leaf and joins the
    /// two halves of every split; returns the indices of `area`'s rooms in `layout`.
    fn partition(&self, area: GridRect, rng: &mut StdRng, layout: &mut Layout) -> Vec<usize> {
        let Some((first, second)) = self.split(area, rng) else {
            return self.place_room(area, rng, layout).into_iter().collect();
        };

        let left = self.partition(first, rng, layout);
        let right = self.partition(second, rng, layout);
        if let Some((a, b)) = closest_pair(&layout.rooms, &left, &right) {
            let corridor = l_corridor(
                centre(layout.rooms[a]),
                centre(layout.rooms[b]),
                rng.random_bool(0.5),
            );
            layout.corridors.extend(corridor);
        }

        left.into_iter().chain(right).collect()
    }

    /// Splits `area` across its longer side at a random point that leaves both parts at
    /// least `min_leaf` wide, or returns `None` when it is too small.
    fn split(&self, area: GridRect, rng: &mut StdRng) -> Option<(GridRect, GridRect)> {
        let vertical = if area.width == area.height {
            rng.random_bool(0.5)
        } else {
            area.width > area.height
        };
        let length = if vertical { area.width } else { area.height };
        if length < 2 * self.min_leaf {
            return None;
        }

        let at = rng.random_range(self.min_leaf..=length - self.min_leaf);
        let origin = area.origin;

        Some(if vertical {
            (
                GridRect::new(origin, at, area.height),
                GridRect::new(
                    GridCoord2D::new(origin.x + at, origin.y),
                    area.width - at,
                    area.height,
                ),
            )
        } else {
            (
                GridRect::new(origin, area.width, at),
                GridRect::new(
                    GridCoord2D::new(origin.x, origin.y + at),
                    area.width,
                    area.height - at,
                ),
            )
        })
    }

    /// Places a random room inside `leaf`, keeping a wall to its border; returns its index,
    /// or `None` when the leaf is too small (a map below twice the leaf size).
    fn place_room(&self, leaf: GridRect, rng: &mut StdRng, layout: &mut Layout) -> Option<usize> {
        let (space_x, space_y) = (leaf.width.checked_sub(2)?, leaf.height.checked_sub(2)?);
        let min = self.min_room.min(space_x).min(space_y);
        if min == 0 {
            return None;
        }

        let width = rng.random_range(min..=space_x);
        let height = rng.random_range(min..=space_y);
        let x = leaf.origin.x + 1 + rng.random_range(0..=space_x - width);
        let y = leaf.origin.y + 1 + rng.random_range(0..=space_y - height);
        layout
            .rooms
            .push(GridRect::new(GridCoord2D::new(x, y), width, height));

        Some(layout.rooms.len() - 1)
    }
}

impl Default for BspDungeon {
    fn default() -> Self {
        Self::new_random()
    }
}

/// Returns the rooms `(a, b)`, `a` from `left` and `b` from `right`, with the closest
/// centres.
fn closest_pair(rooms: &[GridRect], left: &[usize], right: &[usize]) -> Option<(usize, usize)> {
    left.iter()
        .flat_map(|&a| right.iter().map(move |&b| (a, b)))
        .min_by_key(|&(a, b)| {
            let (p, q) = (centre(rooms[a]), centre(rooms[b]));
            p.x.abs_diff(q.x) + p.y.abs_diff(q.y)
        })
}

/// Returns the centre tile of `rect`.
fn centre(rect: GridRect) -> GridCoord2D {
    GridCoord2D::new(
        rect.origin.x + rect.width / 2,
        rect.origin.y + rect.height / 2,
    )
}

/// Returns the two one-tile-wide segments of an L-shaped corridor from `from` to `to`,
/// horizontal first or vertical first.
fn l_corridor(from: GridCoord2D, to: GridCoord2D, horizontal_first: bool) -> [GridRect; 2] {
    let elbow = if horizontal_first {
        GridCoord2D::new(to.x, from.y)
    } else {
        GridCoord2D::new(from.x, to.y)
    };

    [segment(from, elbow), segment(elbow, to)]
}

/// Returns the straight one-tile-wide rectangle from `a` to `b`, which share a row or column.
fn segment(a: GridCoord2D, b: GridCoord2D) -> GridRect {
    let origin = GridCoord2D::new(a.x.min(b.x), a.y.min(b.y));

    GridRect::new(origin, a.x.abs_diff(b.x) + 1, a.y.abs_diff(b.y) + 1)
}

/// Sets every tile of `rect` to floor.
fn fill(dungeon: &mut DungeonGrid, rect: GridRect) {
    for coord in rect.coords() {
        dungeon.set(coord, TileType::Floor);
    }
}

/// Removes corridor floors with at most one floor neighbour, repeatedly, so no corridor
/// stub is left; room floors stay.
fn remove_dead_ends(dungeon: &mut DungeonGrid, rooms: &[GridRect]) {
    loop {
        let stubs: Vec<GridCoord2D> = dungeon
            .floor_iter()
            .filter(|&coord| !rooms.iter().any(|room| room.contains(coord)))
            .filter(|&coord| {
                dungeon
                    .neighbour_mask4(coord, |t| t == Some(TileType::Floor))
                    .count_ones()
                    <= 1
            })
            .collect();
        if stubs.is_empty() {
            return;
        }

        for coord in stubs {
            dungeon.set(coord, TileType::Empty);
        }
    }
}

/// Places walls, reports them, sets the exit to the floor farthest from the first room and
/// reports completion.
fn finish<V: DungeonGenerationVisitor>(
    dungeon: &mut DungeonGrid,
    rooms: &[GridRect],
    visitor: &mut V,
) {
    dungeon.place_walls8();
    for y in 0..dungeon.height() {
        for x in 0..dungeon.width() {
            let coord = GridCoord2D::new(x, y);
            if dungeon.get(coord) == Some(TileType::Wall) {
                visitor.on_step(&DungeonGenerationStep::PlaceWall { coord });
            }
        }
    }

    let farthest = rooms
        .first()
        .and_then(|&room| flood(dungeon, centre(room)).last().copied());
    if let Some(exit) = farthest {
        dungeon.set_exit(exit);
        visitor.on_step(&DungeonGenerationStep::SetExit { coord: exit });
    }

    visitor.on_step(&DungeonGenerationStep::Complete);
}

/// Reports every room, then the corridor floors outside rooms in flood order from the first
/// room.
fn report_floors<V: DungeonGenerationVisitor>(
    dungeon: &DungeonGrid,
    rooms: &[GridRect],
    visitor: &mut V,
) {
    for &rect in rooms {
        visitor.on_step(&DungeonGenerationStep::PlaceRoom { rect });
    }

    let order = rooms
        .first()
        .map(|&room| flood(dungeon, centre(room)))
        .unwrap_or_default();
    for coord in order {
        if !rooms.iter().any(|room| room.contains(coord)) {
            visitor.on_step(&DungeonGenerationStep::PlaceFloor { coord });
        }
    }
}
