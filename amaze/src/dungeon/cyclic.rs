//! Cyclic dungeons with locks and keys, after the cycles of Unexplored.

use crate::prelude_alloc::*;
#[cfg(feature = "evolve")]
mod genes;
mod mission;
#[cfg(test)]
mod tests;

use super::carving::{centre, fill, l_corridor};
use super::{DungeonGenerationStep, DungeonGenerationVisitor, DungeonGrid, TileType};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use crate::grid_rect::GridRect;
pub(crate) use mission::Mission;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

/// A locked door: a corridor tile that only opens with the key of its lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockedDoor {
    /// The door tile; a floor tile of the grid.
    pub coord: GridCoord2D,
    /// The lock, an index into [`CyclicLayout::keys`].
    pub lock: usize,
}

/// A generated cyclic dungeon: its tiles plus the rooms and the lock-and-key puzzle.
///
/// The puzzle can always be solved: every key lies in a room reachable from the entrance
/// with the keys of lower-numbered locks, and the goal sits behind the last lock.
#[derive(Debug, Clone)]
pub struct CyclicLayout {
    /// The tiles. Doors are floor; [`doors`](Self::doors) says which are locked.
    pub grid: DungeonGrid,
    /// The rooms, in macro-cell order.
    pub rooms: Vec<GridRect>,
    /// The entrance room, an index into [`rooms`](Self::rooms).
    pub start: usize,
    /// The goal room, an index into [`rooms`](Self::rooms); the exit is its centre.
    pub goal: usize,
    /// The locked doors.
    pub doors: Vec<LockedDoor>,
    /// For each lock, the room holding its key, an index into [`rooms`](Self::rooms).
    pub keys: Vec<usize>,
}

/// Cyclic dungeon generation (after Boris the Brave's write-up of Unexplored and Joris
/// Dormans' mission graphs): a mission graph grows on a grid of macro cells by rewrite
/// rules, starting from one cycle through the entrance. Rules extend a cycle with a detour,
/// add a locked shortcut next to a detour, or hang a dead-end room off a room; finally the
/// goal room is attached behind a lock far from the entrance and every key is placed where
/// it can be reached. Each macro cell then gets a room, and each link a corridor whose door
/// sits on the boundary between the two cells.
///
/// # Examples
///
/// ```
/// use amaze::dungeon::CyclicDungeon;
///
/// let layout = CyclicDungeon::new(3).generate(6, 5);
/// assert_eq!(layout.keys.len(), layout.doors.len());
/// assert!(layout.grid.exit().is_some());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CyclicDungeon {
    /// Seed of the random number generator.
    seed: u64,
    /// Size of a macro cell in tiles, at least 5.
    cell_size: usize,
    /// Rewrite rules to apply after the first cycle.
    rewrites: usize,
}

impl CyclicDungeon {
    /// Creates a generator with 9-tile macro cells and 8 rewrites that always produces the
    /// same dungeon for the same seed.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            cell_size: 9,
            rewrites: 8,
        }
    }

    #[cfg(feature = "std")]
    /// Creates a generator with a random seed.
    #[must_use]
    pub fn new_random() -> Self {
        Self::new(rand::random())
    }

    /// Sets the size of a macro cell in tiles.
    ///
    /// # Panics
    ///
    /// Panics when `cell_size` is below 5, too small for a room with walls.
    #[must_use]
    pub const fn with_cell_size(mut self, cell_size: usize) -> Self {
        assert!(cell_size >= 5, "macro cells need at least 5 tiles");
        self.cell_size = cell_size;
        self
    }

    /// Sets how many rewrite rules to apply; rules that do not fit are skipped.
    #[must_use]
    pub const fn with_rewrites(mut self, rewrites: usize) -> Self {
        self.rewrites = rewrites;
        self
    }

    /// Generates a dungeon of `cols` × `rows` macro cells.
    ///
    /// # Panics
    ///
    /// Panics when `cols` or `rows` is below 2, too few for a cycle.
    #[must_use]
    pub fn generate(&self, cols: usize, rows: usize) -> CyclicLayout {
        self.generate_with(cols, rows, &mut ())
    }

    /// Generates a dungeon and reports its rooms, corridor segments, walls, the exit at the
    /// goal and completion to `visitor`.
    ///
    /// # Panics
    ///
    /// Panics when `cols` or `rows` is below 2, too few for a cycle.
    pub fn generate_with<V: DungeonGenerationVisitor>(
        &self,
        cols: usize,
        rows: usize,
        visitor: &mut V,
    ) -> CyclicLayout {
        assert!(
            cols >= 2 && rows >= 2,
            "a cycle needs at least 2 × 2 macro cells"
        );
        let mut rng = StdRng::seed_from_u64(self.seed);
        let mission = Mission::grow(cols, rows, self.rewrites, &mut rng);

        self.layout(&mission, &mut rng, visitor)
    }

    /// Lays out `mission`: a random room in each occupied macro cell, an L-shaped corridor
    /// per link with its door on the cell boundary, then walls and the exit.
    pub(crate) fn layout<V: DungeonGenerationVisitor>(
        &self,
        mission: &Mission,
        rng: &mut StdRng,
        visitor: &mut V,
    ) -> CyclicLayout {
        let mut grid =
            DungeonGrid::new(mission.cols * self.cell_size, mission.rows * self.cell_size);

        let cells: Vec<usize> = (0..mission.occupied.len())
            .filter(|&c| mission.occupied[c])
            .collect();
        let rooms: Vec<GridRect> = cells
            .iter()
            .map(|&cell| self.room(mission, cell, rng))
            .collect();
        let room_of = |cell: usize| cells.binary_search(&cell).expect("links join rooms");
        for &rect in &rooms {
            fill(&mut grid, rect);
            visitor.on_step(&DungeonGenerationStep::PlaceRoom { rect });
        }

        let mut doors = Vec::new();
        for link in &mission.links {
            let (a, b) = (rooms[room_of(link.a)], rooms[room_of(link.b)]);
            let segments = l_corridor(centre(a), centre(b), link.a.abs_diff(link.b) == 1);
            for rect in segments {
                fill(&mut grid, rect);
                visitor.on_step(&DungeonGenerationStep::PlaceCorridor { rect });
            }

            if let Some(lock) = link.lock {
                let coord = self.door(mission, link.a, link.b, &segments);
                doors.push(LockedDoor { coord, lock });
            }
        }

        let layout = CyclicLayout {
            start: room_of(mission.start),
            goal: room_of(mission.goal),
            keys: mission.keys.iter().map(|&cell| room_of(cell)).collect(),
            grid,
            rooms,
            doors,
        };

        finish(layout, visitor)
    }

    /// Returns a random room inside macro cell `cell`, keeping its outer ring of tiles free
    /// so rooms and corridors of different cells only meet where a corridor crosses.
    fn room(&self, mission: &Mission, cell: usize, rng: &mut StdRng) -> GridRect {
        let size = self.cell_size;
        let (width, height) = (
            rng.random_range(3..=size - 2),
            rng.random_range(3..=size - 2),
        );
        let x = (cell % mission.cols) * size + rng.random_range(1..=size - 1 - width);
        let y = (cell / mission.cols) * size + rng.random_range(1..=size - 1 - height);

        GridRect::new(GridCoord2D::new(x, y), width, height)
    }

    /// Returns the corridor tile in cell `b` on its edge facing cell `a`: the only tile
    /// where the corridor between them crosses the cell boundary.
    fn door(&self, mission: &Mission, a: usize, b: usize, segments: &[GridRect]) -> GridCoord2D {
        let size = self.cell_size;
        let macro_cell = |coord: GridCoord2D| (coord.y / size) * mission.cols + coord.x / size;
        let faces_a = |coord: GridCoord2D| {
            let (x, y) = (coord.x, coord.y);
            [
                (x.wrapping_sub(1), y),
                (x + 1, y),
                (x, y.wrapping_sub(1)),
                (x, y + 1),
            ]
            .into_iter()
            .any(|(x, y)| {
                x != usize::MAX && y != usize::MAX && macro_cell(GridCoord2D::new(x, y)) == a
            })
        };

        segments
            .iter()
            .flat_map(|rect| rect.coords())
            .find(|&coord| macro_cell(coord) == b && faces_a(coord))
            .expect("a corridor between neighbouring cells crosses their boundary")
    }
}

#[cfg(feature = "std")]
impl Default for CyclicDungeon {
    fn default() -> Self {
        Self::new_random()
    }
}

/// Places walls, reports them, sets the exit to the goal room's centre and reports
/// completion.
fn finish<V: DungeonGenerationVisitor>(mut layout: CyclicLayout, visitor: &mut V) -> CyclicLayout {
    let grid = &mut layout.grid;
    grid.place_walls8();
    for y in 0..grid.height() {
        for x in 0..grid.width() {
            let coord = GridCoord2D::new(x, y);
            if grid.get(coord) == Some(TileType::Wall) {
                visitor.on_step(&DungeonGenerationStep::PlaceWall { coord });
            }
        }
    }

    let exit = centre(layout.rooms[layout.goal]);
    grid.set_exit(exit);
    visitor.on_step(&DungeonGenerationStep::SetExit { coord: exit });
    visitor.on_step(&DungeonGenerationStep::Complete);

    layout
}
