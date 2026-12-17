//! Blobby recursive division on any topology.

use super::division::{Cut, divide};
use super::{CellVisitor, MazeGenerator, rng_from};
use crate::topology::{PassageGrid, Topology};

/// Blobby recursive division: split each region by growing two random seeds until they
/// meet, open one gap in the border between them, and divide both blobs again.
///
/// Unlike [`RecursiveDivision`](super::RecursiveDivision) there are no straight-line
/// artifacts, and it works on any topology, masks and irregular grids included. With
/// [`with_room_size`](Self::with_room_size), small blobs stay open rooms.
///
/// See Jamis Buck, <https://weblog.jamisbuck.org/2015/1/15/better-recursive-division-algorithm.html>.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlobbyDivision {
    /// Seed of the random number generator.
    seed: u64,
    /// Regions of at most this many cells stay open as rooms; `0` for a perfect maze.
    room_size: usize,
}

impl BlobbyDivision {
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
impl Default for BlobbyDivision {
    fn default() -> Self {
        Self::new_random()
    }
}

impl MazeGenerator for BlobbyDivision {
    fn carve<T: Topology, V: CellVisitor>(&self, grid: &mut PassageGrid<T>, visitor: &mut V) {
        let mut rng = rng_from(self.seed);
        divide(grid, Cut::Blobby, self.room_size, &mut rng, visitor);
    }

    fn name(&self) -> &'static str {
        "blobby-division"
    }

    fn description(&self) -> &'static str {
        "Splits regions by growing two random blobs, recursively"
    }
}
