//! Recursive division on any topology.

use super::division::{Cut, divide};
use super::{CellVisitor, MazeGenerator, rng_from};
use crate::topology::{PassageGrid, Topology};

/// Recursive division: split the grid with a straight wall that has one gap, then divide
/// both halves the same way. Long straight walls give a strong TRON-grid look.
///
/// Walls run through the cell centres across the longer side of each region, so on a
/// [`SquareTopology`](crate::topology::SquareTopology) this is the classic algorithm and on
/// other grids a close analogue. Where a wall splits a side into several pieces, every
/// piece gets its own gap, so the maze stays perfect. With
/// [`with_room_size`](Self::with_room_size), small regions stay open rooms.
///
/// See Walter D. Pullen, <https://www.astrolog.org/labyrnth/algrithm.htm>.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecursiveDivision {
    /// Seed of the random number generator.
    seed: u64,
    /// Regions of at most this many cells stay open as rooms; `0` for a perfect maze.
    room_size: usize,
}

impl RecursiveDivision {
    /// Creates a generator for perfect mazes that always produces the same maze for the same
    /// seed.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self { seed, room_size: 0 }
    }

    #[cfg(feature = "std")]
    /// Creates a generator with a random seed.
    #[must_use]
    pub fn new_random() -> Self {
        Self::new(rand::random())
    }

    /// Leaves regions of at most `room_size` cells undivided, as open rooms. The maze then
    /// has loops inside the rooms; `0` turns rooms off again.
    #[must_use]
    pub const fn with_room_size(mut self, room_size: usize) -> Self {
        self.room_size = room_size;
        self
    }

    /// Returns the seed.
    #[must_use]
    pub const fn seed(&self) -> u64 {
        self.seed
    }

    /// Returns the largest region that stays an open room; `0` when rooms are off.
    #[must_use]
    pub const fn room_size(&self) -> usize {
        self.room_size
    }
}

#[cfg(feature = "std")]
impl Default for RecursiveDivision {
    fn default() -> Self {
        Self::new_random()
    }
}

impl MazeGenerator for RecursiveDivision {
    fn carve<T: Topology, V: CellVisitor>(&self, grid: &mut PassageGrid<T>, visitor: &mut V) {
        let mut rng = rng_from(self.seed);
        divide(grid, Cut::Straight, self.room_size, &mut rng, visitor);
    }

    fn name(&self) -> &'static str {
        "recursive-division"
    }

    fn description(&self) -> &'static str {
        "Splits regions with straight walls with one gap, recursively"
    }
}
