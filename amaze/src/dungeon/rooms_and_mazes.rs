//! Bob Nystrom's "Rooms and Mazes" dungeons.

use super::{DungeonGenerationStep, DungeonGenerationVisitor, DungeonGrid, TileType};
use crate::generators::{RecursiveBacktracker, RoomMaze, place_rooms};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use crate::grid_rect::GridRect;
use crate::postprocess::sparsify;
use crate::topology::{CellId, PassageGrid, SquareTopology, Topology};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::collections::VecDeque;

#[cfg(test)]
mod tests;

/// Rooms and Mazes (Bob Nystrom, 2014): scatter rooms, fill the space between them with a
/// winding maze, join everything through doors (plus a few extra for loops), then remove
/// every dead end so only corridors between rooms remain.
///
/// Sizes are in maze cells; the tile grid is `2 × cells + 1` wide and high, with walls
/// between cells, so rooms are `2 × size - 1` tiles across.
///
/// # Examples
///
/// ```
/// use amaze::dungeon::RoomsAndMazes;
/// use amaze::preamble::GetCoordinateBounds2D;
///
/// let dungeon = RoomsAndMazes::new(7).generate(20, 15);
/// assert_eq!((dungeon.width(), dungeon.height()), (41, 31));
/// assert!(dungeon.exit().is_some());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomsAndMazes {
    /// Seed of the random number generator.
    seed: u64,
    /// Rooms to try to place; overlapping attempts are dropped.
    room_attempts: usize,
    /// Smallest room side, in cells. At least 1.
    min_room: usize,
    /// Largest room side, in cells. At least `min_room`.
    max_room: usize,
    /// Doors opened beyond those that connect everything, for loops.
    extra_doors: usize,
}

impl RoomsAndMazes {
    /// Creates a generator with Nystrom-like defaults (40 room attempts of 2 to 4 cells, 3
    /// extra doors) that always produces the same dungeon for the same seed.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            room_attempts: 40,
            min_room: 2,
            max_room: 4,
            extra_doors: 3,
        }
    }

    /// Creates a generator with a random seed.
    #[must_use]
    pub fn new_random() -> Self {
        Self::new(rand::random())
    }

    /// Sets how many rooms to try and their side lengths in cells.
    ///
    /// # Panics
    ///
    /// Panics when `min_room` is zero or larger than `max_room`.
    #[must_use]
    pub const fn with_rooms(mut self, attempts: usize, min_room: usize, max_room: usize) -> Self {
        assert!(
            min_room > 0 && min_room <= max_room,
            "room sizes must satisfy 0 < min <= max"
        );
        self.room_attempts = attempts;
        self.min_room = min_room;
        self.max_room = max_room;
        self
    }

    /// Sets how many doors open beyond those that connect everything.
    #[must_use]
    pub const fn with_extra_doors(mut self, extra_doors: usize) -> Self {
        self.extra_doors = extra_doors;
        self
    }

    /// Returns the seed.
    #[must_use]
    pub const fn seed(&self) -> u64 {
        self.seed
    }

    /// Generates a dungeon `width` × `height` cells large.
    #[must_use]
    pub fn generate(&self, width: usize, height: usize) -> DungeonGrid {
        self.generate_with(width, height, &mut ())
    }

    /// Generates a dungeon and reports it to `visitor`: each room, then the corridor floors
    /// flooding out from the first room, then the walls, then completion.
    pub fn generate_with<V: DungeonGenerationVisitor>(
        &self,
        width: usize,
        height: usize,
        visitor: &mut V,
    ) -> DungeonGrid {
        let mut rng = StdRng::seed_from_u64(self.seed);
        let topology = SquareTopology::new(width, height);
        let rooms = place_rooms(
            &topology,
            self.room_attempts,
            self.min_room,
            self.max_room,
            rng.next_u64(),
        );
        let maze_seed = rng.next_u64();
        let mut passages =
            RoomMaze::new(&rooms, RecursiveBacktracker::new(maze_seed), rng.next_u64())
                .with_extra_doors(self.extra_doors)
                .generate(topology);
        sparsify(&mut passages, 1.0, rng.next_u64());

        let mut dungeon = tiles_from_passages(&passages);
        report(&mut dungeon, &passages, &rooms, visitor);

        dungeon
    }
}

impl Default for RoomsAndMazes {
    fn default() -> Self {
        Self::new_random()
    }
}

/// Returns the tile of `cell`: odd coordinates, with walls between cells.
fn cell_tile(topology: &SquareTopology, cell: CellId) -> GridCoord2D {
    let coord = topology.coord(cell);

    GridCoord2D::new(2 * coord.x + 1, 2 * coord.y + 1)
}

/// Draws the passages as floor tiles: every open cell, every open passage between two
/// cells, and the corner between four cells joined all round (inside rooms), so rooms have
/// no pillars. Walls surround every floor, diagonals included.
#[must_use]
pub fn tiles_from_passages(passages: &PassageGrid<SquareTopology>) -> DungeonGrid {
    let topology = passages.topology();
    let mut dungeon = DungeonGrid::new(2 * topology.width() + 1, 2 * topology.height() + 1);
    for cell in topology.cells().filter(|&cell| passages.degree(cell) > 0) {
        let tile = cell_tile(topology, cell);
        dungeon.set(tile, TileType::Floor);
        if passages.is_open(cell, SquareTopology::EAST) {
            dungeon.set(GridCoord2D::new(tile.x + 1, tile.y), TileType::Floor);
        }

        if passages.is_open(cell, SquareTopology::SOUTH) {
            dungeon.set(GridCoord2D::new(tile.x, tile.y + 1), TileType::Floor);
        }

        if is_open_square(passages, cell) {
            dungeon.set(GridCoord2D::new(tile.x + 1, tile.y + 1), TileType::Floor);
        }
    }

    dungeon.place_walls8();
    dungeon
}

/// Returns whether `cell` and its east, south and south-east neighbours are joined in a
/// ring of four open passages.
fn is_open_square(passages: &PassageGrid<SquareTopology>, cell: CellId) -> bool {
    let topology = passages.topology();
    let (Some(east), Some(south)) = (
        topology.neighbour(cell, SquareTopology::EAST),
        topology.neighbour(cell, SquareTopology::SOUTH),
    ) else {
        return false;
    };

    passages.is_open(cell, SquareTopology::EAST)
        && passages.is_open(cell, SquareTopology::SOUTH)
        && passages.is_open(east, SquareTopology::SOUTH)
        && passages.is_open(south, SquareTopology::EAST)
}

/// Reports the finished dungeon: rooms, corridor floors in flood order from the first
/// room, walls, completion; sets the exit to the floor farthest from the first room
/// (breadth-first order ends at a farthest tile). Without rooms, dead-end removal leaves
/// no floor, so there is nothing to report.
fn report<V: DungeonGenerationVisitor>(
    dungeon: &mut DungeonGrid,
    passages: &PassageGrid<SquareTopology>,
    rooms: &[Vec<CellId>],
    visitor: &mut V,
) {
    let topology = passages.topology();
    for room in rooms {
        let (first, last) = (
            cell_tile(topology, room[0]),
            cell_tile(topology, room[room.len() - 1]),
        );
        let rect = GridRect::new(first, last.x - first.x + 1, last.y - first.y + 1);
        visitor.on_step(&DungeonGenerationStep::PlaceRoom { rect });
    }

    let start = rooms.first().map(|room| cell_tile(topology, room[0]));
    let order = start.map(|start| flood(dungeon, start)).unwrap_or_default();
    for &coord in &order {
        visitor.on_step(&DungeonGenerationStep::PlaceFloor { coord });
    }

    for coord in walls(dungeon) {
        visitor.on_step(&DungeonGenerationStep::PlaceWall { coord });
    }

    if let Some(&exit) = order.last() {
        dungeon.set_exit(exit);
        visitor.on_step(&DungeonGenerationStep::SetExit { coord: exit });
    }

    visitor.on_step(&DungeonGenerationStep::Complete);
}

/// Returns the floor tiles reachable from `start` through edge neighbours, nearest first;
/// empty when `start` is not floor.
#[must_use]
pub fn flood(dungeon: &DungeonGrid, start: GridCoord2D) -> Vec<GridCoord2D> {
    if dungeon.get(start) != Some(TileType::Floor) {
        return Vec::new();
    }

    let mut seen = std::collections::HashSet::from([start]);
    let mut queue = VecDeque::from([start]);
    let mut order = Vec::new();
    while let Some(coord) = queue.pop_front() {
        order.push(coord);
        let neighbours = [
            (coord.x.wrapping_sub(1), coord.y),
            (coord.x + 1, coord.y),
            (coord.x, coord.y.wrapping_sub(1)),
            (coord.x, coord.y + 1),
        ];
        for (x, y) in neighbours {
            let next = GridCoord2D::new(x, y);
            if dungeon.get(next) == Some(TileType::Floor) && seen.insert(next) {
                queue.push_back(next);
            }
        }
    }

    order
}

/// Returns the wall tiles of `dungeon`, row by row.
fn walls(dungeon: &DungeonGrid) -> Vec<GridCoord2D> {
    (0..dungeon.height())
        .flat_map(|y| (0..dungeon.width()).map(move |x| GridCoord2D::new(x, y)))
        .filter(|&coord| dungeon.get(coord) == Some(TileType::Wall))
        .collect()
}
