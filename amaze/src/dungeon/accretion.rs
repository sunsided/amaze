//! Room accretion dungeons with Brogue-style shapes, loops and lakes.

use crate::prelude_alloc::*;
mod shapes;
#[cfg(test)]
mod tests;

pub use shapes::RoomShape;

use super::{DungeonGenerationStep, DungeonGenerationVisitor, DungeonGrid, TileType};
use crate::collections::{HashMap, VecDeque};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use rand::rngs::StdRng;
use rand::seq::IndexedRandom;
use rand::{RngExt, SeedableRng};

/// The four edge directions as `(dx, dy)`, y growing downwards.
const DIRECTIONS: [(isize, isize); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// Room accretion (`RogueBasin`'s dungeon-building algorithm, with Brogue's shapes): start
/// with one room in the middle, then again and again pick a random [`RoomShape`] and try to
/// attach it through a one-tile door on the wall of the dungeon, keeping it only where it
/// fits with a wall all round. Afterwards, Brogue-style loops open walls between floors that
/// are far apart through the dungeon, and lakes flood areas without cutting the map apart.
///
/// # Examples
///
/// ```
/// use amaze::dungeon::RoomAccretion;
///
/// let dungeon = RoomAccretion::new(4).generate(60, 40);
/// let exit = dungeon.exit().unwrap();
/// assert_eq!(dungeon.reachable_floors(exit).len(), dungeon.floor_count());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomAccretion {
    /// Seed of the random number generator.
    seed: u64,
    /// Rooms to try to attach.
    room_attempts: usize,
    /// Door sites tried per room before giving up on it.
    door_attempts: usize,
    /// Extra doors to open between distant floors.
    loops: usize,
    /// A loop opens only where the walk around is longer than this, in tiles.
    min_detour: usize,
    /// Lakes to try to flood.
    lakes: usize,
}

impl RoomAccretion {
    /// Creates a generator with 60 room attempts, 4 loops with a detour of at least 20 tiles
    /// and 2 lakes, that always produces the same dungeon for the same seed.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            room_attempts: 60,
            door_attempts: 40,
            loops: 4,
            min_detour: 20,
            lakes: 2,
        }
    }

    #[cfg(feature = "std")]
    /// Creates a generator with a random seed.
    #[must_use]
    pub fn new_random() -> Self {
        Self::new(rand::random())
    }

    /// Sets how many rooms to try to attach.
    #[must_use]
    pub const fn with_room_attempts(mut self, room_attempts: usize) -> Self {
        self.room_attempts = room_attempts;
        self
    }

    /// Sets how many loops to open and the shortest detour that makes one worthwhile.
    #[must_use]
    pub const fn with_loops(mut self, loops: usize, min_detour: usize) -> Self {
        self.loops = loops;
        self.min_detour = min_detour;
        self
    }

    /// Sets how many lakes to try to flood.
    #[must_use]
    pub const fn with_lakes(mut self, lakes: usize) -> Self {
        self.lakes = lakes;
        self
    }

    /// Generates a dungeon `width` × `height` tiles large.
    #[must_use]
    pub fn generate(&self, width: usize, height: usize) -> DungeonGrid {
        self.generate_with(width, height, &mut ())
    }

    /// Generates a dungeon and reports every floor as it is carved (room by room, each
    /// with its door), the loops, the lakes, walls, the exit and completion.
    ///
    /// # Panics
    ///
    /// Does not panic in practice: the only `expect` picks from
    /// [`RoomShape::ALL`], which is never empty.
    pub fn generate_with<V: DungeonGenerationVisitor>(
        &self,
        width: usize,
        height: usize,
        visitor: &mut V,
    ) -> DungeonGrid {
        let mut rng = StdRng::seed_from_u64(self.seed);
        let mut dungeon = DungeonGrid::new(width, height);
        let Some(start) = place_first_room(&mut dungeon, &mut rng, visitor) else {
            visitor.on_step(&DungeonGenerationStep::Complete);
            return dungeon;
        };

        for _ in 0..self.room_attempts {
            let shape = *RoomShape::ALL.choose(&mut rng).expect("shapes exist");
            let tiles = shape.tiles(&mut rng);
            self.attach(&mut dungeon, &tiles, &mut rng, visitor);
        }

        add_loops(&mut dungeon, self.loops, self.min_detour, &mut rng, visitor);
        for _ in 0..self.lakes {
            flood_lake(&mut dungeon, &mut rng, visitor);
        }

        finish(&mut dungeon, start, visitor);
        dungeon
    }

    /// Tries random door sites until the room `tiles` fits beyond one, then carves room and
    /// door.
    fn attach<V: DungeonGenerationVisitor>(
        &self,
        dungeon: &mut DungeonGrid,
        tiles: &[GridCoord2D],
        rng: &mut StdRng,
        visitor: &mut V,
    ) {
        let floors = sorted_floors(dungeon);
        for _ in 0..self.door_attempts {
            let floor = *floors.choose(rng).expect("the first room exists");
            let direction = *DIRECTIONS.choose(rng).expect("directions exist");
            let Some(door) = door_site(dungeon, floor, direction) else {
                continue;
            };
            let Some(placed) = place_beyond(dungeon, tiles, door, direction, rng) else {
                continue;
            };

            for coord in placed.into_iter().chain([door]) {
                dungeon.set(coord, TileType::Floor);
                visitor.on_step(&DungeonGenerationStep::PlaceFloor { coord });
            }
            return;
        }
    }
}

#[cfg(feature = "std")]
impl Default for RoomAccretion {
    fn default() -> Self {
        Self::new_random()
    }
}

/// Carves a random rectangle in the middle of the map and returns one of its tiles, or
/// returns `None` when the map is too small for a room with walls.
fn place_first_room<V: DungeonGenerationVisitor>(
    dungeon: &mut DungeonGrid,
    rng: &mut StdRng,
    visitor: &mut V,
) -> Option<GridCoord2D> {
    let (width, height) = (dungeon.width(), dungeon.height());
    if width < 5 || height < 5 {
        return None;
    }

    let room_width = rng.random_range(3..=(width - 2).min(9));
    let room_height = rng.random_range(3..=(height - 2).min(7));
    let origin = GridCoord2D::new((width - room_width) / 2, (height - room_height) / 2);
    for y in origin.y..origin.y + room_height {
        for x in origin.x..origin.x + room_width {
            let coord = GridCoord2D::new(x, y);
            dungeon.set(coord, TileType::Floor);
            visitor.on_step(&DungeonGenerationStep::PlaceFloor { coord });
        }
    }

    Some(origin)
}

/// Returns `coord` moved by `(dx, dy)` times `steps`, or `None` outside the map.
fn step(
    dungeon: &DungeonGrid,
    coord: GridCoord2D,
    (dx, dy): (isize, isize),
    steps: isize,
) -> Option<GridCoord2D> {
    let x = coord.x.checked_add_signed(dx * steps)?;
    let y = coord.y.checked_add_signed(dy * steps)?;

    (x < dungeon.width() && y < dungeon.height()).then(|| GridCoord2D::new(x, y))
}

/// Returns the empty tile next to `floor` in `direction` if it can become a door: its two
/// sides across the direction are not floor, so the door sits in a straight wall.
fn door_site(
    dungeon: &DungeonGrid,
    floor: GridCoord2D,
    direction: (isize, isize),
) -> Option<GridCoord2D> {
    let door = step(dungeon, floor, direction, 1)?;
    let side = (direction.1, direction.0);
    let blocked =
        |coord: Option<GridCoord2D>| coord.is_none_or(|c| dungeon.get(c) != Some(TileType::Floor));
    let straight = blocked(step(dungeon, door, side, 1)) && blocked(step(dungeon, door, side, -1));

    (dungeon.get(door) == Some(TileType::Empty) && straight).then_some(door)
}

/// Places the room `tiles` beyond `door` in `direction`, entering through one of its tiles
/// at the back, and returns the map tiles it covers if it fits: inside the map with a
/// border, and with only empty tiles in and around it.
fn place_beyond(
    dungeon: &DungeonGrid,
    tiles: &[GridCoord2D],
    door: GridCoord2D,
    direction: (isize, isize),
    rng: &mut StdRng,
) -> Option<Vec<GridCoord2D>> {
    let depth = |t: &GridCoord2D| direction.0 * as_signed(t.x) + direction.1 * as_signed(t.y);
    let back = tiles.iter().map(depth).min()?;
    let entries: Vec<&GridCoord2D> = tiles.iter().filter(|t| depth(t) == back).collect();
    let entry = **entries.choose(rng)?;
    let target = step(dungeon, door, direction, 1)?;

    let shift = (
        as_signed(target.x) - as_signed(entry.x),
        as_signed(target.y) - as_signed(entry.y),
    );
    let placed: Vec<GridCoord2D> = tiles
        .iter()
        .map(|t| step(dungeon, *t, (shift.0, shift.1), 1))
        .collect::<Option<_>>()?;

    let fits = placed.iter().all(|&coord| {
        let inside = coord.x > 0
            && coord.y > 0
            && coord.x + 1 < dungeon.width()
            && coord.y + 1 < dungeon.height();
        inside && dungeon.neighbour_mask8(coord, |t| t != Some(TileType::Empty)) == 0
    });

    fits.then_some(placed)
}

/// Returns the floors row by row; [`DungeonGrid::floor_iter`] runs column by column.
fn sorted_floors(dungeon: &DungeonGrid) -> Vec<GridCoord2D> {
    let mut floors: Vec<GridCoord2D> = dungeon.floor_iter().collect();
    floors.sort_unstable_by_key(|coord| (coord.y, coord.x));

    floors
}

/// Converts a tile coordinate to a signed offset.
fn as_signed(value: usize) -> isize {
    isize::try_from(value).expect("tile coordinates fit in isize")
}

/// Opens up to `count` walls between two floors on opposite sides whose walk around is
/// longer than `min_detour` (Brogue's loops).
fn add_loops<V: DungeonGenerationVisitor>(
    dungeon: &mut DungeonGrid,
    count: usize,
    min_detour: usize,
    rng: &mut StdRng,
    visitor: &mut V,
) {
    let mut opened = 0;
    let mut candidates: Vec<(GridCoord2D, GridCoord2D, GridCoord2D)> = loop_sites(dungeon);
    candidates.sort_unstable_by_key(|&(wall, _, _)| (wall.y, wall.x));
    for _ in 0..candidates.len() {
        if opened == count || candidates.is_empty() {
            return;
        }

        let index = rng.random_range(0..candidates.len());
        let (wall, a, b) = candidates.swap_remove(index);
        if dungeon.get(wall) == Some(TileType::Empty) && !within(dungeon, a, b, min_detour) {
            dungeon.set(wall, TileType::Floor);
            visitor.on_step(&DungeonGenerationStep::PlaceFloor { coord: wall });
            opened += 1;
        }
    }
}

/// Returns the empty tiles with floor on two opposite sides, with those two floors.
fn loop_sites(dungeon: &DungeonGrid) -> Vec<(GridCoord2D, GridCoord2D, GridCoord2D)> {
    let mut sites = Vec::new();
    for y in 1..dungeon.height().saturating_sub(1) {
        for x in 1..dungeon.width().saturating_sub(1) {
            let wall = GridCoord2D::new(x, y);
            if dungeon.get(wall) != Some(TileType::Empty) {
                continue;
            }

            for (a, b) in [((x - 1, y), (x + 1, y)), ((x, y - 1), (x, y + 1))] {
                let (a, b) = (GridCoord2D::new(a.0, a.1), GridCoord2D::new(b.0, b.1));
                if dungeon.get(a) == Some(TileType::Floor)
                    && dungeon.get(b) == Some(TileType::Floor)
                {
                    sites.push((wall, a, b));
                }
            }
        }
    }

    sites
}

/// Returns whether floor `to` is at most `limit` steps from floor `from` through floors.
fn within(dungeon: &DungeonGrid, from: GridCoord2D, to: GridCoord2D, limit: usize) -> bool {
    let mut distance = HashMap::from([(from, 0)]);
    let mut queue = VecDeque::from([from]);
    while let Some(coord) = queue.pop_front() {
        if coord == to {
            return true;
        }

        let steps = distance[&coord];
        if steps == limit {
            continue;
        }

        for direction in DIRECTIONS {
            let Some(next) = step(dungeon, coord, direction, 1) else {
                continue;
            };
            if dungeon.get(next) == Some(TileType::Floor) && !distance.contains_key(&next) {
                distance.insert(next, steps + 1);
                queue.push_back(next);
            }
        }
    }

    false
}

/// Floods a random blob of floor with water, unless that would split the floors apart or
/// drown more than a tenth of them.
fn flood_lake<V: DungeonGenerationVisitor>(
    dungeon: &mut DungeonGrid,
    rng: &mut StdRng,
    visitor: &mut V,
) {
    let floors = sorted_floors(dungeon);
    let Some(&anchor) = floors.choose(rng) else {
        return;
    };

    let blob = RoomShape::Cave.tiles(rng);
    let centre_x = as_signed(blob.iter().map(|t| t.x).max().unwrap_or(0) / 2);
    let centre_y = as_signed(blob.iter().map(|t| t.y).max().unwrap_or(0) / 2);
    let lake: Vec<GridCoord2D> = blob
        .iter()
        .filter_map(|t| {
            step(
                dungeon,
                anchor,
                (as_signed(t.x) - centre_x, as_signed(t.y) - centre_y),
                1,
            )
        })
        .filter(|&coord| dungeon.get(coord) == Some(TileType::Floor))
        .collect();
    if lake.is_empty() || lake.len() * 10 > floors.len() {
        return;
    }

    for &coord in &lake {
        dungeon.set(coord, TileType::Water);
    }

    let remaining = dungeon.floor_count();
    let start = dungeon.floor_iter().next();
    if start.is_none_or(|start| dungeon.reachable_floors(start).len() != remaining) {
        for &coord in &lake {
            dungeon.set(coord, TileType::Floor);
        }
        return;
    }

    for coord in lake {
        visitor.on_step(&DungeonGenerationStep::PlaceWater { coord });
    }
}

/// Places walls (also around water), reports them, sets the exit to the floor farthest from
/// `start` (or the nearest floor to it) and reports completion.
fn finish<V: DungeonGenerationVisitor>(
    dungeon: &mut DungeonGrid,
    start: GridCoord2D,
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

    let origin = if dungeon.get(start) == Some(TileType::Floor) {
        Some(start)
    } else {
        sorted_floors(dungeon).first().copied()
    };
    if let Some(exit) = origin.and_then(|origin| dungeon.reachable_floors(origin).last().copied()) {
        dungeon.set_exit(exit);
        visitor.on_step(&DungeonGenerationStep::SetExit { coord: exit });
    }

    visitor.on_step(&DungeonGenerationStep::Complete);
}
