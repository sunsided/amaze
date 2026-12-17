//! Grid-based dungeons: one room or junction per macro cell.

use super::carving::{centre, fill, finish, l_corridor, remove_dead_ends};
use super::{DungeonGenerationStep, DungeonGenerationVisitor, DungeonGrid};
use crate::generators::MazeGenerator;
use crate::grid_coord_2d::GridCoord2D;
use crate::grid_rect::GridRect;
use crate::postprocess::{LoopRule, add_loops};
use crate::prelude_alloc::*;
use crate::topology::{CellId, PassageGrid, SquareTopology, Topology};
use rand::rngs::StdRng;
use rand::{Rng, RngExt, SeedableRng};

#[cfg(test)]
mod tests;

/// A grid-based dungeon (RogueBasin): the map is split into `columns` × `rows` macro cells
/// of `cell_size` tiles, a maze over the macro grid decides which neighbouring cells are
/// joined, and each cell holds a room (with probability `room_chance`) or a corridor
/// junction. Junctions that end up as dead ends are removed, so a layout without rooms is
/// empty.
///
/// The macro maze comes from `make(seed)`, so any generator shapes the layout; `extra_links`
/// adds loops to it.
///
/// # Examples
///
/// ```
/// use amaze::dungeon::GridDungeon;
/// use amaze::generators::Wilson;
///
/// let dungeon = GridDungeon::new(5, 4, 3, Wilson::new).generate();
/// assert!(dungeon.exit().is_some());
/// ```
#[derive(Debug, Clone, Copy)]
pub struct GridDungeon<F> {
    /// Seed of the random number generator.
    seed: u64,
    /// Macro cells across.
    columns: usize,
    /// Macro cells down.
    rows: usize,
    /// Tiles per macro cell side. At least 5, so a room of 3 fits with walls.
    cell_size: usize,
    /// Probability that a macro cell holds a room instead of a junction, `0..=1`.
    room_chance: f64,
    /// Extra macro passages for loops.
    extra_links: usize,
    /// Creates the macro maze generator from its seed.
    make: F,
}

impl<G: MazeGenerator, F: Fn(u64) -> G> GridDungeon<F> {
    /// Creates a dungeon of `columns` × `rows` macro cells of 9 tiles, three quarters of them
    /// rooms, with the macro maze made by `make`.
    #[must_use]
    pub const fn new(seed: u64, columns: usize, rows: usize, make: F) -> Self {
        Self {
            seed,
            columns,
            rows,
            cell_size: 9,
            room_chance: 0.75,
            extra_links: 0,
            make,
        }
    }

    /// Sets the macro cell size in tiles.
    ///
    /// # Panics
    ///
    /// Panics when `cell_size` is below 5.
    #[must_use]
    pub const fn with_cell_size(mut self, cell_size: usize) -> Self {
        assert!(
            cell_size >= 5,
            "a macro cell needs room for a 3-tile room and walls"
        );
        self.cell_size = cell_size;
        self
    }

    /// Sets the probability that a macro cell holds a room; values outside `0..=1` are
    /// clamped.
    ///
    /// # Panics
    ///
    /// Panics when `room_chance` is NaN.
    #[must_use]
    pub const fn with_room_chance(mut self, room_chance: f64) -> Self {
        assert!(!room_chance.is_nan(), "the room chance must be a number");
        self.room_chance = room_chance.clamp(0.0, 1.0);
        self
    }

    /// Adds `extra_links` passages to the macro maze, which become loops.
    #[must_use]
    pub const fn with_extra_links(mut self, extra_links: usize) -> Self {
        self.extra_links = extra_links;
        self
    }

    /// Generates the dungeon, `columns × cell_size` by `rows × cell_size` tiles.
    #[must_use]
    pub fn generate(&self) -> DungeonGrid {
        self.generate_with(&mut ())
    }

    /// Generates the dungeon and reports rooms, corridor segments, walls, the exit and
    /// completion to `visitor`.
    pub fn generate_with<V: DungeonGenerationVisitor>(&self, visitor: &mut V) -> DungeonGrid {
        let mut rng = StdRng::seed_from_u64(self.seed);
        let mut links =
            (self.make)(rng.next_u64()).generate(SquareTopology::new(self.columns, self.rows));
        add_loops(
            &mut links,
            self.extra_links,
            LoopRule::Random,
            rng.next_u64(),
        );

        let mut dungeon =
            DungeonGrid::new(self.columns * self.cell_size, self.rows * self.cell_size);
        let (rooms, anchors) = self.place_rooms(links.topology(), &mut rng);
        for &rect in &rooms {
            fill(&mut dungeon, rect);
            visitor.on_step(&DungeonGenerationStep::PlaceRoom { rect });
        }

        for rect in corridors(&links, &anchors, &mut rng) {
            fill(&mut dungeon, rect);
            visitor.on_step(&DungeonGenerationStep::PlaceCorridor { rect });
        }

        remove_dead_ends(&mut dungeon, &rooms);
        finish(&mut dungeon, &rooms, visitor);

        dungeon
    }

    /// Returns the rooms and, for every macro cell, the tile its corridors meet at: the
    /// room's centre or a random junction.
    fn place_rooms(
        &self,
        macro_grid: &SquareTopology,
        rng: &mut StdRng,
    ) -> (Vec<GridRect>, Vec<GridCoord2D>) {
        let mut rooms = Vec::new();
        let mut anchors = Vec::new();
        for cell in macro_grid.cells() {
            let coord = macro_grid.coord(cell);
            let origin = GridCoord2D::new(coord.x * self.cell_size, coord.y * self.cell_size);
            let space = self.cell_size - 2;
            if rng.random_bool(self.room_chance) {
                let (width, height) = (rng.random_range(3..=space), rng.random_range(3..=space));
                let x = origin.x + 1 + rng.random_range(0..=space - width);
                let y = origin.y + 1 + rng.random_range(0..=space - height);
                let room = GridRect::new(GridCoord2D::new(x, y), width, height);
                anchors.push(centre(room));
                rooms.push(room);
            } else {
                let x = origin.x + 1 + rng.random_range(0..space);
                let y = origin.y + 1 + rng.random_range(0..space);
                anchors.push(GridCoord2D::new(x, y));
            }
        }

        (rooms, anchors)
    }
}

/// Returns the L-shaped corridor segments joining the anchors of every pair of macro cells
/// the macro maze links.
fn corridors(
    links: &PassageGrid<SquareTopology>,
    anchors: &[GridCoord2D],
    rng: &mut StdRng,
) -> Vec<GridRect> {
    let topology = links.topology();
    let mut segments = Vec::new();
    for cell in topology.cells() {
        for slot in [SquareTopology::EAST, SquareTopology::SOUTH] {
            let Some(next): Option<CellId> = topology.neighbour(cell, slot) else {
                continue;
            };
            if links.is_open(cell, slot) {
                segments.extend(l_corridor(
                    anchors[cell],
                    anchors[next],
                    rng.random_bool(0.5),
                ));
            }
        }
    }

    segments
}
