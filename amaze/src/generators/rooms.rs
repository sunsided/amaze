//! Mazes around pre-carved open rooms.

use super::{CellStep, CellVisitor, MazeGenerator};
use crate::generators::helpers::union_find::UnionFind;
use crate::grid_coord_2d::GridCoord2D;
use crate::grid_rect::GridRect;
use crate::prelude_alloc::*;
use crate::topology::{CellId, Masked, PassageGrid, SquareTopology, Topology};
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{RngExt, SeedableRng};

#[cfg(test)]
mod tests;

/// A maze generated around open rooms: the rooms are masked out, `generator` fills the rest,
/// every room is opened inside, and doors join rooms and maze into one connected map.
///
/// Rooms are cell sets of the topology, so any topology works; [`place_rooms`] scatters
/// rectangles on square grids. Doors are chosen like Kruskal: random walls between a room
/// and the maze (or another room) open while they join parts not yet joined, then
/// up to `extra_doors` more open anywhere along room walls for loops. Doors only join rooms
/// to what they touch: the map is connected when the generator spans each part of the
/// maze between the rooms (every generic generator does) and no crossing rule blocks a
/// door on a room wall.
///
/// # Examples
///
/// ```
/// use amaze::generators::{RoomMaze, Wilson, place_rooms};
/// use amaze::topology::SquareTopology;
///
/// let topology = SquareTopology::new(30, 20);
/// let rooms = place_rooms(&topology, 6, 3, 6, 1);
/// let maze = RoomMaze::new(&rooms, Wilson::new(2), 3).generate(topology);
/// assert!(maze.is_connected());
/// ```
#[derive(Debug, Clone)]
pub struct RoomMaze<'a, G> {
    /// The rooms, as disjoint cell sets.
    rooms: &'a [Vec<CellId>],
    /// Generates the maze between the rooms.
    generator: G,
    /// Seed of the random number generator for the doors.
    seed: u64,
    /// Doors opened beyond those needed to connect everything.
    extra_doors: usize,
}

impl<'a, G: MazeGenerator> RoomMaze<'a, G> {
    /// Creates a maze around `rooms`, filled by `generator`, with doors chosen by `seed`.
    #[must_use]
    pub const fn new(rooms: &'a [Vec<CellId>], generator: G, seed: u64) -> Self {
        Self {
            rooms,
            generator,
            seed,
            extra_doors: 0,
        }
    }

    /// Opens up to `extra_doors` more doors along room walls, which adds loops; fewer when
    /// the room walls run out.
    #[must_use]
    pub const fn with_extra_doors(mut self, extra_doors: usize) -> Self {
        self.extra_doors = extra_doors;
        self
    }

    /// Generates the map on `topology`.
    ///
    /// # Panics
    ///
    /// Panics when two rooms share a cell or a room names a cell outside the topology.
    #[must_use]
    pub fn generate<T: Topology + Clone>(&self, topology: T) -> PassageGrid<T> {
        self.generate_with(topology, &mut ())
    }

    /// Generates the map on `topology`, reporting the maze's steps, then the rooms opening,
    /// then the doors, then [`CellStep::Complete`].
    ///
    /// # Panics
    ///
    /// Panics when two rooms share a cell or a room names a cell outside the topology.
    pub fn generate_with<T: Topology + Clone, V: CellVisitor>(
        &self,
        topology: T,
        visitor: &mut V,
    ) -> PassageGrid<T> {
        let room_of = self.room_of(&topology);
        let mut grid = PassageGrid::new(topology.clone());
        self.carve_maze(topology, &room_of, &mut grid, visitor);
        self.open_rooms(&mut grid, visitor);
        self.open_doors(&mut grid, &room_of, visitor);
        visitor.on_step(CellStep::Complete);

        grid
    }

    /// Returns the room of every cell, or `None` for maze cells.
    fn room_of<T: Topology>(&self, topology: &T) -> Vec<Option<usize>> {
        let mut room_of = vec![None; topology.cell_count()];
        for (room, cells) in self.rooms.iter().enumerate() {
            for &cell in cells {
                assert!(
                    cell < room_of.len(),
                    "room {room} names cell {cell} outside the grid"
                );
                assert!(room_of[cell].is_none(), "rooms share cell {cell}");
                room_of[cell] = Some(room);
            }
        }

        room_of
    }

    /// Generates the maze on the cells outside rooms and copies it into `grid`.
    fn carve_maze<T: Topology, V: CellVisitor>(
        &self,
        topology: T,
        room_of: &[Option<usize>],
        grid: &mut PassageGrid<T>,
        visitor: &mut V,
    ) {
        let masked = Masked::new(topology, |cell| room_of[cell].is_none());
        let mut maze = PassageGrid::new(masked);
        let mut placed = UnmaskVisitor {
            cells: maze
                .topology()
                .cells()
                .map(|cell| maze.topology().inner_cell(cell))
                .collect(),
            inner: visitor,
        };
        self.generator.carve(&mut maze, &mut placed);

        for cell in maze.topology().cells() {
            for slot in 0..maze.topology().slot_count(cell) {
                if maze.is_open(cell, slot) {
                    grid.set_slot(maze.topology().inner_cell(cell), slot, true);
                }
            }
        }
    }

    /// Opens every passage between two cells of the same room that the topology permits.
    fn open_rooms<T: Topology, V: CellVisitor>(&self, grid: &mut PassageGrid<T>, visitor: &mut V) {
        for cells in self.rooms {
            for &cell in cells {
                visitor.on_step(CellStep::Visit { cell });
                for (slot, next) in grid.topology().neighbour_slots(cell).collect::<Vec<_>>() {
                    if cell < next && cells.contains(&next) && grid.can_open(cell, slot) {
                        grid.set_slot(cell, slot, true);
                        visitor.on_step(CellStep::Carve {
                            from: cell,
                            to: next,
                        });
                    }
                }
            }
        }
    }

    /// Opens doors on room walls until rooms and maze parts are joined, then the extra ones.
    fn open_doors<T: Topology, V: CellVisitor>(
        &self,
        grid: &mut PassageGrid<T>,
        room_of: &[Option<usize>],
        visitor: &mut V,
    ) {
        let mut rng = StdRng::seed_from_u64(self.seed);
        let mut walls = room_walls(grid, room_of);
        walls.shuffle(&mut rng);

        let mut parts = UnionFind::new(grid.topology().cell_count());
        for cell in grid.topology().cells() {
            for next in grid.open_neighbours(cell).collect::<Vec<_>>() {
                parts.union(cell, next);
            }
        }

        let mut extra = self.extra_doors;
        for (cell, slot, next) in walls {
            let joins = parts.find(cell) != parts.find(next);
            if !(joins || extra > 0) || !grid.can_open(cell, slot) {
                continue;
            }

            if !joins {
                extra -= 1;
            }
            parts.union(cell, next);
            grid.set_slot(cell, slot, true);
            visitor.on_step(CellStep::Carve {
                from: cell,
                to: next,
            });
        }
    }
}

/// Returns the closed walls `(cell, slot, neighbour)` between a room cell and a cell outside
/// that room, each once.
fn room_walls<T: Topology>(
    grid: &PassageGrid<T>,
    room_of: &[Option<usize>],
) -> Vec<(CellId, usize, CellId)> {
    let mut walls = Vec::new();
    for cell in grid
        .topology()
        .cells()
        .filter(|&cell| room_of[cell].is_some())
    {
        for (slot, next) in grid.topology().neighbour_slots(cell) {
            let other_room = room_of[next].is_some_and(|room| Some(room) != room_of[cell]);
            let maze = room_of[next].is_none();
            if (maze || (other_room && cell < next)) && !grid.is_open(cell, slot) {
                walls.push((cell, slot, next));
            }
        }
    }

    walls
}

/// Forwards the steps of a generator on a masked topology with inner cell ids.
struct UnmaskVisitor<'a, V> {
    /// The inner cell of every masked cell.
    cells: Vec<CellId>,
    /// The visitor that receives the translated steps.
    inner: &'a mut V,
}

impl<V: CellVisitor> CellVisitor for UnmaskVisitor<'_, V> {
    fn on_step(&mut self, step: CellStep) {
        let map = |cell: CellId| self.cells[cell];
        let step = match step {
            CellStep::Visit { cell } => CellStep::Visit { cell: map(cell) },
            CellStep::Carve { from, to } => CellStep::Carve {
                from: map(from),
                to: map(to),
            },
            CellStep::Backtrack { to } => CellStep::Backtrack { to: map(to) },
            CellStep::AddToFrontier { cell } => CellStep::AddToFrontier { cell: map(cell) },
            CellStep::Complete => CellStep::Complete,
        };
        self.inner.on_step(step);
    }
}

/// Scatters up to `count` rectangular rooms, `min_size` to `max_size` cells on a side, over
/// a square grid, keeping a gap of at least one cell between rooms; returns each room's
/// cells. Gives up on a room after 30 attempts to place it.
///
/// # Panics
///
/// Panics when `min_size` is zero or larger than `max_size`.
#[must_use]
pub fn place_rooms(
    topology: &SquareTopology,
    count: usize,
    min_size: usize,
    max_size: usize,
    seed: u64,
) -> Vec<Vec<CellId>> {
    assert!(
        min_size > 0 && min_size <= max_size,
        "room sizes must satisfy 0 < min <= max"
    );

    let mut rng = StdRng::seed_from_u64(seed);
    let mut placed: Vec<GridRect> = Vec::new();
    for _ in 0..count {
        let fits = (0..30).find_map(|_| {
            let rect = random_rect(topology, min_size, max_size, &mut rng)?;
            (!placed.iter().any(|other| other.collides(&rect))).then_some(rect)
        });
        placed.extend(fits);
    }

    placed
        .iter()
        .map(|rect| {
            rect.coords()
                .map(|coord| topology.cell_at(coord).expect("rooms lie inside the grid"))
                .collect()
        })
        .collect()
}

/// Returns a random rectangle inside `topology`, or `None` when even `min_size` does not fit.
fn random_rect(
    topology: &SquareTopology,
    min_size: usize,
    max_size: usize,
    rng: &mut StdRng,
) -> Option<GridRect> {
    let width = rng.random_range(min_size..=max_size);
    let height = rng.random_range(min_size..=max_size);
    if width > topology.width() || height > topology.height() {
        return None;
    }

    let x = rng.random_range(0..=topology.width() - width);
    let y = rng.random_range(0..=topology.height() - height);

    Some(GridRect::new(GridCoord2D::new(x, y), width, height))
}
