//! TinyKeep-style dungeons: separated rooms joined along a Delaunay-based spanning tree.

use crate::prelude_alloc::*;
pub(crate) mod delaunay;
#[cfg(test)]
mod tests;

use super::{DungeonGenerationStep, DungeonGenerationVisitor, DungeonGrid, TileType};
use crate::generators::helpers::union_find::UnionFind;
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use crate::grid_rect::GridRect;
use delaunay::delaunay_edges;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{RngExt, SeedableRng};

/// A rectangle in unbounded tile space: inclusive corners, which may be negative while rooms
/// are pushed apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Area {
    /// Left column.
    x0: i64,
    /// Top row.
    y0: i64,
    /// Right column, at least `x0`.
    x1: i64,
    /// Bottom row, at least `y0`.
    y1: i64,
}

impl Area {
    /// Returns the area `width` × `height` with its top-left corner at `(x, y)`.
    const fn new(x: i64, y: i64, width: i64, height: i64) -> Self {
        Self {
            x0: x,
            y0: y,
            x1: x + width - 1,
            y1: y + height - 1,
        }
    }

    /// Returns the number of tiles.
    const fn size(self) -> i64 {
        (self.x1 - self.x0 + 1) * (self.y1 - self.y0 + 1)
    }

    /// Returns the centre tile.
    const fn centre(self) -> (i64, i64) {
        (
            i64::midpoint(self.x0, self.x1),
            i64::midpoint(self.y0, self.y1),
        )
    }

    /// Returns how far `self` and `other`, each grown by `gap`, overlap along x and y; both
    /// are positive exactly when they are closer than `gap`.
    fn overlap(self, other: Self, gap: i64) -> (i64, i64) {
        let x = self.x1.min(other.x1) - self.x0.max(other.x0) + 1 + gap;
        let y = self.y1.min(other.y1) - self.y0.max(other.y0) + 1 + gap;

        (x, y)
    }

    /// Returns `self` moved by `(dx, dy)`.
    const fn shifted(self, dx: i64, dy: i64) -> Self {
        Self {
            x0: self.x0 + dx,
            y0: self.y0 + dy,
            x1: self.x1 + dx,
            y1: self.y1 + dy,
        }
    }
}

/// A TinyKeep-style dungeon (Phi Dinh's `TinyKeep`, as described on Reddit and many blogs):
/// scatter rooms of random size in a disc, push overlapping rooms apart, pick the larger
/// ones as main rooms, join them along the minimum spanning tree of their centres plus a
/// share of the remaining Delaunay edges for loops, and keep the smaller rooms the corridors
/// run through.
///
/// The map is as large as the dungeon needs; it does not take a size.
///
/// # Examples
///
/// ```
/// use amaze::dungeon::TinyKeep;
///
/// let dungeon = TinyKeep::new(2).generate();
/// let exit = dungeon.exit().unwrap();
/// assert_eq!(dungeon.reachable_floors(exit).len(), dungeon.floor_count());
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TinyKeep {
    /// Seed of the random number generator.
    seed: u64,
    /// Rooms scattered before separation.
    rooms: usize,
    /// Largest room side, in tiles; the smallest is 3.
    max_room: usize,
    /// Share of the non-tree Delaunay edges that become loop corridors, `0..=1`.
    loop_share: f64,
}

impl TinyKeep {
    /// Creates a generator with 40 rooms of up to 11 tiles and 15 % loops that always
    /// produces the same dungeon for the same seed.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            rooms: 40,
            max_room: 11,
            loop_share: 0.15,
        }
    }

    #[cfg(feature = "std")]
    /// Creates a generator with a random seed.
    #[must_use]
    pub fn new_random() -> Self {
        Self::new(rand::random())
    }

    /// Sets how many rooms to scatter and their largest side; no rooms give an empty
    /// dungeon without exit.
    ///
    /// # Panics
    ///
    /// Panics when `max_room` is below 3.
    #[must_use]
    pub const fn with_rooms(mut self, rooms: usize, max_room: usize) -> Self {
        assert!(max_room >= 3, "rooms are at least 3 tiles across");
        self.rooms = rooms;
        self.max_room = max_room;
        self
    }

    /// Sets the share of non-tree Delaunay edges that become loops; values outside `0..=1`
    /// are clamped.
    ///
    /// # Panics
    ///
    /// Panics when `loop_share` is NaN.
    #[must_use]
    pub const fn with_loop_share(mut self, loop_share: f64) -> Self {
        assert!(!loop_share.is_nan(), "the loop share must be a number");
        self.loop_share = loop_share.clamp(0.0, 1.0);
        self
    }

    /// Generates the dungeon.
    #[must_use]
    pub fn generate(&self) -> DungeonGrid {
        self.generate_with(&mut ())
    }

    /// Generates the dungeon and reports its rooms, corridor segments, walls, exit and
    /// completion to `visitor`.
    pub fn generate_with<V: DungeonGenerationVisitor>(&self, visitor: &mut V) -> DungeonGrid {
        let mut rng = StdRng::seed_from_u64(self.seed);
        let rooms = separate(self.scatter(&mut rng));
        let main = main_rooms(&rooms);
        let links = self.links(&rooms, &main, &mut rng);
        let corridors: Vec<Area> = links
            .iter()
            .flat_map(|&(a, b)| corridor(rooms[a], rooms[b], rng.random_bool(0.5)))
            .collect();
        let kept: Vec<Area> = rooms
            .iter()
            .enumerate()
            .filter(|&(index, room)| main.contains(&index) || touches(*room, &corridors))
            .map(|(_, &room)| room)
            .collect();

        draw(&kept, &corridors, visitor)
    }

    /// Scatters the rooms in a disc that grows with their number.
    #[expect(
        clippy::cast_precision_loss,
        reason = "room counts stay far below 2^52, so the cast to f64 is exact"
    )]
    fn scatter(&self, rng: &mut StdRng) -> Vec<Area> {
        let radius = (self.rooms as f64).sqrt() * 4.0;
        let max = i64::try_from(self.max_room).expect("room sizes fit in i64");

        (0..self.rooms)
            .map(|_| {
                let (width, height) = (rng.random_range(3..=max), rng.random_range(3..=max));
                let distance = radius * rng.random::<f64>().sqrt();
                let angle = core::f64::consts::TAU * rng.random::<f64>();
                let (x, y) = (distance * angle.cos(), distance * angle.sin());

                Area::new(round(x) - width / 2, round(y) - height / 2, width, height)
            })
            .collect()
    }

    /// Returns the room pairs to join: the minimum spanning tree of the main rooms' centres,
    /// plus `loop_share` of the other Delaunay edges.
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "centres and edge counts stay far below 2^52, so the casts to f64 are exact; \
                  the rounded edge share is in 0..=extra.len(), so the cast back fits usize"
    )]
    fn links(&self, rooms: &[Area], main: &[usize], rng: &mut StdRng) -> Vec<(usize, usize)> {
        let centres: Vec<(i64, i64)> = main.iter().map(|&m| rooms[m].centre()).collect();
        let mut tree = minimum_spanning_tree(&centres);
        let points: Vec<(f64, f64)> = centres.iter().map(|&(x, y)| (x as f64, y as f64)).collect();
        let mut extra: Vec<(usize, usize)> = delaunay_edges(&points)
            .into_iter()
            .filter(|edge| !tree.contains(edge))
            .collect();
        extra.shuffle(rng);

        let take = (extra.len() as f64 * self.loop_share).round() as usize;
        tree.extend(extra.into_iter().take(take));

        tree.into_iter().map(|(a, b)| (main[a], main[b])).collect()
    }
}

#[cfg(feature = "std")]
impl Default for TinyKeep {
    fn default() -> Self {
        Self::new_random()
    }
}

/// Rounds a coordinate to the nearest tile.
fn round(value: f64) -> i64 {
    // Coordinates stay within a few hundred tiles.
    #[expect(clippy::cast_possible_truncation, reason = "coordinates are small")]
    let tile = value.round() as i64;

    tile
}

/// Pushes overlapping rooms apart, along the axis that needs the shorter push, until every
/// two rooms keep a wall between them; drops rooms still overlapping after 2,000 rounds,
/// largest first.
fn separate(mut rooms: Vec<Area>) -> Vec<Area> {
    for _ in 0..2000 {
        let mut moved = false;
        for i in 0..rooms.len() {
            for j in i + 1..rooms.len() {
                let (x, y) = rooms[i].overlap(rooms[j], 1);
                if x <= 0 || y <= 0 {
                    continue;
                }

                moved = true;
                let (ci, cj) = (rooms[i].centre(), rooms[j].centre());
                if x <= y {
                    let sign = if ci.0 <= cj.0 { 1 } else { -1 };
                    rooms[i] = rooms[i].shifted(-sign * (x / 2), 0);
                    rooms[j] = rooms[j].shifted(sign * (x - x / 2), 0);
                } else {
                    let sign = if ci.1 <= cj.1 { 1 } else { -1 };
                    rooms[i] = rooms[i].shifted(0, -sign * (y / 2));
                    rooms[j] = rooms[j].shifted(0, sign * (y - y / 2));
                }
            }
        }

        if !moved {
            return rooms;
        }
    }

    // Keep the largest rooms first: they are the candidates for main rooms.
    rooms.sort_by_key(|room| core::cmp::Reverse(room.size()));
    let mut kept: Vec<Area> = Vec::new();
    for room in rooms {
        if kept.iter().all(|&other| {
            let (x, y) = room.overlap(other, 1);
            x <= 0 || y <= 0
        }) {
            kept.push(room);
        }
    }

    kept
}

/// Returns the indices of the rooms at least 1.25 times the mean size, or of the two largest
/// rooms when fewer qualify.
fn main_rooms(rooms: &[Area]) -> Vec<usize> {
    let total: i64 = rooms.iter().map(|room| room.size()).sum();
    let count = i64::try_from(rooms.len().max(1)).expect("room counts fit in i64");
    let main: Vec<usize> = (0..rooms.len())
        .filter(|&r| rooms[r].size() * 4 * count >= total * 5)
        .collect();
    if main.len() >= 2 {
        return main;
    }

    let mut by_size: Vec<usize> = (0..rooms.len()).collect();
    by_size.sort_by_key(|&r| core::cmp::Reverse(rooms[r].size()));
    by_size.truncate(2);
    by_size.sort_unstable();

    by_size
}

/// Returns the edges `(a, b)`, `a < b`, of the minimum spanning tree of the complete graph
/// over `points` (Kruskal), which is always connected, unlike a degenerate triangulation.
fn minimum_spanning_tree(points: &[(i64, i64)]) -> Vec<(usize, usize)> {
    let mut edges: Vec<(i64, usize, usize)> = (0..points.len())
        .flat_map(|a| (a + 1..points.len()).map(move |b| (a, b)))
        .map(|(a, b)| {
            let (dx, dy) = (points[a].0 - points[b].0, points[a].1 - points[b].1);
            (dx * dx + dy * dy, a, b)
        })
        .collect();
    edges.sort_unstable();

    let mut sets = UnionFind::new(points.len());
    edges
        .into_iter()
        .filter(|&(_, a, b)| sets.union(a, b))
        .map(|(_, a, b)| (a, b))
        .collect()
}

/// Returns the one-tile-wide segments joining rooms `a` and `b`: straight where they share
/// columns or rows, L-shaped between their centres otherwise.
fn corridor(a: Area, b: Area, horizontal_first: bool) -> Vec<Area> {
    let (overlap_left, overlap_right) = (a.x0.max(b.x0), a.x1.min(b.x1));
    if overlap_left <= overlap_right {
        let x = i64::midpoint(overlap_left, overlap_right);
        return vec![span((x, a.centre().1), (x, b.centre().1))];
    }

    let (overlap_top, overlap_bottom) = (a.y0.max(b.y0), a.y1.min(b.y1));
    if overlap_top <= overlap_bottom {
        let y = i64::midpoint(overlap_top, overlap_bottom);
        return vec![span((a.centre().0, y), (b.centre().0, y))];
    }

    let (from, to) = (a.centre(), b.centre());
    let elbow = if horizontal_first {
        (to.0, from.1)
    } else {
        (from.0, to.1)
    };

    vec![span(from, elbow), span(elbow, to)]
}

/// Returns the straight segment between two tiles that share a row or column.
fn span(a: (i64, i64), b: (i64, i64)) -> Area {
    Area {
        x0: a.0.min(b.0),
        y0: a.1.min(b.1),
        x1: a.0.max(b.0),
        y1: a.1.max(b.1),
    }
}

/// Returns whether any corridor tile lies in `room`.
fn touches(room: Area, corridors: &[Area]) -> bool {
    corridors.iter().any(|c| {
        let (x, y) = room.overlap(*c, 0);
        x > 0 && y > 0
    })
}

/// Draws rooms and corridors into a map with a two-tile margin, reports them and finishes.
fn draw<V: DungeonGenerationVisitor>(
    rooms: &[Area],
    corridors: &[Area],
    visitor: &mut V,
) -> DungeonGrid {
    let all = rooms.iter().chain(corridors);
    let min_x = all.clone().map(|a| a.x0).min().unwrap_or(0) - 2;
    let min_y = all.clone().map(|a| a.y0).min().unwrap_or(0) - 2;
    let max_x = all.clone().map(|a| a.x1).max().unwrap_or(0) + 2;
    let max_y = all.map(|a| a.y1).max().unwrap_or(0) + 2;
    let size =
        |low: i64, high: i64| usize::try_from(high - low + 1).expect("the map has a positive size");
    let mut dungeon = DungeonGrid::new(size(min_x, max_x), size(min_y, max_y));
    let to_rect = |area: Area| {
        let origin = GridCoord2D::new(size(min_x, area.x0) - 1, size(min_y, area.y0) - 1);
        GridRect::new(origin, size(area.x0, area.x1), size(area.y0, area.y1))
    };

    for &room in rooms {
        let rect = to_rect(room);
        rect.coords()
            .for_each(|coord| dungeon.set(coord, TileType::Floor));
        visitor.on_step(&DungeonGenerationStep::PlaceRoom { rect });
    }

    for &segment in corridors {
        let rect = to_rect(segment);
        rect.coords()
            .for_each(|coord| dungeon.set(coord, TileType::Floor));
        visitor.on_step(&DungeonGenerationStep::PlaceCorridor { rect });
    }

    finish(
        &mut dungeon,
        rooms.first().map(|&room| to_rect(room).origin),
        visitor,
    );
    dungeon
}

/// Places walls, reports them, sets the exit to the floor farthest from `start` and reports
/// completion.
fn finish<V: DungeonGenerationVisitor>(
    dungeon: &mut DungeonGrid,
    start: Option<GridCoord2D>,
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

    if let Some(exit) = start.and_then(|start| dungeon.reachable_floors(start).last().copied()) {
        dungeon.set_exit(exit);
        visitor.on_step(&DungeonGenerationStep::SetExit { coord: exit });
    }

    visitor.on_step(&DungeonGenerationStep::Complete);
}
