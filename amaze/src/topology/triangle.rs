//! The triangle grid (Pullen's "delta" mazes) as a [`Topology`].

use super::square::index_as_f32;
use super::{CellId, Point2, Topology};
use crate::grid_coord_2d::GridCoord2D;
use crate::prelude_alloc::*;

/// Height of an equilateral triangle with unit edges: `√3 / 2`.
const TRIANGLE_HEIGHT: f32 = 0.866_025_4;

/// A `width` × `height` grid of equilateral triangles with three neighbours each.
///
/// Cell `(x, y)` points up when `x + y` is even and down otherwise, so every row alternates.
/// Slots follow the polygon sides clockwise:
///
/// - up-pointing: east (`x + 1`), south (`y + 1`), west (`x - 1`);
/// - down-pointing: north (`y - 1`), east (`x + 1`), west (`x - 1`).
///
/// A grid one triangle wide with more than two rows is disconnected: each triangle has only
/// one vertical neighbour, so rows pair up. Generators that walk until every cell is reached
/// (Aldous-Broder) never finish on it; use a width of at least 2.
///
/// Cell ids are row-major (`y * width + x`). Layout unit: one triangle edge; neighbouring
/// cells in a row overlap by half an edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TriangleTopology {
    /// Number of triangles per row.
    width: usize,
    /// Number of rows.
    height: usize,
}

impl TriangleTopology {
    /// Creates a grid with `width` triangles per row and `height` rows.
    #[must_use]
    pub const fn new(width: usize, height: usize) -> Self {
        Self { width, height }
    }

    /// Returns the number of triangles per row.
    #[must_use]
    pub const fn width(&self) -> usize {
        self.width
    }

    /// Returns the number of rows.
    #[must_use]
    pub const fn height(&self) -> usize {
        self.height
    }

    /// Returns the coordinates of `cell`, which must be a valid id.
    #[must_use]
    pub const fn coord(&self, cell: CellId) -> GridCoord2D {
        GridCoord2D {
            x: cell % self.width,
            y: cell / self.width,
        }
    }

    /// Returns whether `cell` points up (its apex at the top).
    #[must_use]
    pub const fn points_up(&self, cell: CellId) -> bool {
        let GridCoord2D { x, y } = self.coord(cell);

        (x + y) % 2 == 0
    }

    /// Returns the cell at offset `(dx, dy)` from `cell`, or `None` outside the grid.
    fn offset(&self, cell: CellId, dx: isize, dy: isize) -> Option<CellId> {
        let GridCoord2D { x, y } = self.coord(cell);
        let x = x.checked_add_signed(dx)?;
        let y = y.checked_add_signed(dy)?;

        (x < self.width && y < self.height).then_some(y * self.width + x)
    }
}

impl Topology for TriangleTopology {
    fn cell_count(&self) -> usize {
        self.width * self.height
    }

    fn slot_count(&self, _cell: CellId) -> usize {
        3
    }

    fn neighbour(&self, cell: CellId, slot: usize) -> Option<CellId> {
        match (self.points_up(cell), slot) {
            (true, 0) | (false, 1) => self.offset(cell, 1, 0),
            (true, 1) => self.offset(cell, 0, 1),
            (false, 0) => self.offset(cell, 0, -1),
            (_, 2) => self.offset(cell, -1, 0),
            _ => None,
        }
    }

    fn cell_polygon(&self, cell: CellId) -> Vec<Point2> {
        let GridCoord2D { x, y } = self.coord(cell);
        let centre_x = 0.5 * index_as_f32(x + 1);
        let top = TRIANGLE_HEIGHT * index_as_f32(y);
        let bottom = top + TRIANGLE_HEIGHT;

        if self.points_up(cell) {
            vec![
                Point2::new(centre_x, top),
                Point2::new(centre_x + 0.5, bottom),
                Point2::new(centre_x - 0.5, bottom),
            ]
        } else {
            vec![
                Point2::new(centre_x - 0.5, top),
                Point2::new(centre_x + 0.5, top),
                Point2::new(centre_x, bottom),
            ]
        }
    }
}
