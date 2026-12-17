//! The rectangular 4-connected grid as a [`Topology`].

use super::{CellId, Point2, Topology};
use crate::direction4::Direction4;
use crate::grid_coord_2d::GridCoord2D;
use crate::prelude_alloc::*;

/// A `width` × `height` grid of unit squares with four neighbours per cell.
///
/// Cell ids are row-major (`y * width + x`), matching [`crate::preamble::Wall4Grid`]. Slots
/// follow the polygon sides clockwise from the top: [`SquareTopology::NORTH`],
/// [`SquareTopology::EAST`], [`SquareTopology::SOUTH`], [`SquareTopology::WEST`]. North is
/// towards `y - 1`.
///
/// Layout unit: one cell edge. Cell `(x, y)` covers `[x, x + 1] × [y, y + 1]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SquareTopology {
    /// Number of columns.
    width: usize,
    /// Number of rows.
    height: usize,
}

impl SquareTopology {
    /// Slot of the northern neighbour (`y - 1`).
    pub const NORTH: usize = 0;
    /// Slot of the eastern neighbour (`x + 1`).
    pub const EAST: usize = 1;
    /// Slot of the southern neighbour (`y + 1`).
    pub const SOUTH: usize = 2;
    /// Slot of the western neighbour (`x - 1`).
    pub const WEST: usize = 3;

    /// Creates a grid with `width` columns and `height` rows.
    #[must_use]
    pub const fn new(width: usize, height: usize) -> Self {
        Self { width, height }
    }

    /// Returns the number of columns.
    #[must_use]
    pub const fn width(&self) -> usize {
        self.width
    }

    /// Returns the number of rows.
    #[must_use]
    pub const fn height(&self) -> usize {
        self.height
    }

    /// Returns the coordinates of `cell`.
    ///
    /// `cell` must be a valid id (below [`Topology::cell_count`]); grids without cells have
    /// no valid ids.
    #[must_use]
    pub const fn coord(&self, cell: CellId) -> GridCoord2D {
        GridCoord2D {
            x: cell % self.width,
            y: cell / self.width,
        }
    }

    /// Returns the id of the cell at `coord`, or `None` when it lies outside the grid.
    #[must_use]
    pub const fn cell_at(&self, coord: GridCoord2D) -> Option<CellId> {
        if coord.x < self.width && coord.y < self.height {
            Some(coord.y * self.width + coord.x)
        } else {
            None
        }
    }

    /// Returns the direction that `slot` points to.
    ///
    /// # Panics
    ///
    /// Panics when `slot` is not one of the four slot constants.
    #[must_use]
    pub fn direction(slot: usize) -> Direction4 {
        Direction4::CARDINALS[slot]
    }

    /// Returns the slot pointing in `direction`, or `None` unless it is a single cardinal
    /// direction.
    #[must_use]
    pub fn slot(direction: Direction4) -> Option<usize> {
        Direction4::CARDINALS.iter().position(|&d| d == direction)
    }
}

impl Topology for SquareTopology {
    fn cell_count(&self) -> usize {
        self.width * self.height
    }

    fn slot_count(&self, _cell: CellId) -> usize {
        4
    }

    fn neighbour(&self, cell: CellId, slot: usize) -> Option<CellId> {
        let coord = self.coord(cell);
        let next = match slot {
            Self::NORTH => coord.up(),
            Self::EAST => coord.right(),
            Self::SOUTH => coord.down(),
            Self::WEST => coord.left(),
            _ => None,
        }?;

        self.cell_at(next)
    }

    fn cell_polygon(&self, cell: CellId) -> Vec<Point2> {
        let GridCoord2D { x, y } = self.coord(cell);
        let (left, top) = (index_as_f32(x), index_as_f32(y));

        vec![
            Point2::new(left, top),
            Point2::new(left + 1.0, top),
            Point2::new(left + 1.0, top + 1.0),
            Point2::new(left, top + 1.0),
        ]
    }

    fn opposite_slot(&self, cell: CellId, slot: usize) -> Option<usize> {
        self.neighbour(cell, slot)?;
        Some((slot + 2) % 4)
    }
}

/// Converts a grid index to a layout coordinate.
///
/// Indices beyond 2²⁴ lose precision in `f32`; layout coordinates only feed rendering, and
/// grids never approach that size per axis.
#[expect(
    clippy::cast_precision_loss,
    reason = "grid axes stay far below 2^24 cells, which f32 holds exactly"
)]
pub(super) fn index_as_f32(index: usize) -> f32 {
    index as f32
}
