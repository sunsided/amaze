//! Solution paths through a maze.

use crate::grid_coord_2d::GridCoord2D;
use crate::prelude_alloc::*;

/// A solution path through a maze.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Path {
    /// The cells from start to end, in walk order.
    cells: Vec<GridCoord2D>,
    /// The number of cells in the path, start and end included.
    pub length: usize,
}

impl Path {
    /// Creates a path that visits `cells` in order.
    #[must_use]
    pub fn new(cells: Vec<GridCoord2D>) -> Self {
        let length = cells.len();
        Self { cells, length }
    }

    /// Returns the cells from start to end.
    #[must_use]
    pub fn cells(&self) -> &[GridCoord2D] {
        &self.cells
    }

    /// Returns the first cell, or `None` for an empty path.
    #[must_use]
    pub fn start(&self) -> Option<GridCoord2D> {
        self.cells.first().copied()
    }

    /// Returns the last cell, or `None` for an empty path.
    #[must_use]
    pub fn end(&self) -> Option<GridCoord2D> {
        self.cells.last().copied()
    }

    /// Tests whether the path has no cells.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    /// Returns an iterator over the cells from start to end.
    pub fn iter(&self) -> core::slice::Iter<'_, GridCoord2D> {
        self.cells.iter()
    }
}

impl IntoIterator for Path {
    type Item = GridCoord2D;
    type IntoIter = alloc::vec::IntoIter<GridCoord2D>;

    fn into_iter(self) -> Self::IntoIter {
        self.cells.into_iter()
    }
}

impl<'a> IntoIterator for &'a Path {
    type Item = &'a GridCoord2D;
    type IntoIter = core::slice::Iter<'a, GridCoord2D>;

    fn into_iter(self) -> Self::IntoIter {
        self.cells.iter()
    }
}
