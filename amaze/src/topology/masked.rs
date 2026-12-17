//! A subset of another topology's cells, for mazes in the shape of text, logos or outlines.

use super::{CellId, Point2, SquareTopology, Topology};
use crate::grid_coord_2d::GridCoord2D;
use crate::prelude_alloc::*;

/// Keeps only some cells of the topology `T`; links to removed cells vanish.
///
/// Kept cells get dense ids in the order of their ids in `T`. Slots, polygons and sides stay
/// those of `T`. A mask may split the grid into several components; the generic generators
/// then carve one tree per component (see [`component_labels`](super::component_labels)).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Masked<T> {
    /// The topology the cells are taken from.
    inner: T,
    /// For each kept cell, its id in `inner`. Sorted ascending.
    cells: Vec<CellId>,
    /// For each cell of `inner`, its id here, or `None` when removed.
    index: Vec<Option<CellId>>,
}

impl<T: Topology> Masked<T> {
    /// Keeps the cells of `inner` for which `keep` returns `true`.
    #[must_use]
    pub fn new(inner: T, mut keep: impl FnMut(CellId) -> bool) -> Self {
        let cells: Vec<CellId> = inner.cells().filter(|&cell| keep(cell)).collect();
        let mut index = vec![None; inner.cell_count()];
        for (id, &cell) in cells.iter().enumerate() {
            index[cell] = Some(id);
        }

        Self {
            inner,
            cells,
            index,
        }
    }

    /// Returns the topology the cells are taken from.
    #[must_use]
    pub const fn inner(&self) -> &T {
        &self.inner
    }

    /// Returns the id in the inner topology of the kept cell `cell`.
    #[must_use]
    pub fn inner_cell(&self, cell: CellId) -> CellId {
        self.cells[cell]
    }

    /// Returns the id of the inner cell `inner`, or `None` when it was removed.
    #[must_use]
    pub fn cell_of(&self, inner: CellId) -> Option<CellId> {
        self.index.get(inner).copied().flatten()
    }
}

impl Masked<SquareTopology> {
    /// Builds a square grid from an ASCII picture: one line per row, one character per
    /// cell. Spaces and `.` mark removed cells; every other character keeps its cell.
    /// Short lines count as padded with removed cells.
    ///
    /// # Examples
    ///
    /// ```
    /// use amaze::topology::{Masked, Topology};
    ///
    /// let ring = Masked::from_ascii("###\n#.#\n###");
    /// assert_eq!(ring.cell_count(), 8);
    /// ```
    #[must_use]
    pub fn from_ascii(picture: &str) -> Self {
        let rows: Vec<Vec<char>> = picture.lines().map(|line| line.chars().collect()).collect();
        let width = rows.iter().map(Vec::len).max().unwrap_or(0);
        let square = SquareTopology::new(width, rows.len());

        Self::new(square, |cell| {
            let GridCoord2D { x, y } = square.coord(cell);
            rows[y].get(x).is_some_and(|&c| c != ' ' && c != '.')
        })
    }
}

impl<T: Topology> Topology for Masked<T> {
    fn cell_count(&self) -> usize {
        self.cells.len()
    }

    fn slot_count(&self, cell: CellId) -> usize {
        self.inner.slot_count(self.cells[cell])
    }

    fn neighbour(&self, cell: CellId, slot: usize) -> Option<CellId> {
        self.cell_of(self.inner.neighbour(self.cells[cell], slot)?)
    }

    fn cell_polygon(&self, cell: CellId) -> Vec<Point2> {
        self.inner.cell_polygon(self.cells[cell])
    }

    fn opposite_slot(&self, cell: CellId, slot: usize) -> Option<usize> {
        self.neighbour(cell, slot)?;

        self.inner.opposite_slot(self.cells[cell], slot)
    }

    fn crossing(&self, cell: CellId, slot: usize) -> Option<(CellId, usize)> {
        let (other, other_slot) = self.inner.crossing(self.cells[cell], slot)?;

        let other = self.cell_of(other)?;

        // A crossing passage leading out of the mask can never be open.
        self.neighbour(other, other_slot)?;

        Some((other, other_slot))
    }

    fn permits(&self, cell: CellId, slot: usize, is_open: &dyn Fn(CellId, usize) -> bool) -> bool {
        let inner_open =
            |inner, inner_slot| self.cell_of(inner).is_some_and(|c| is_open(c, inner_slot));

        self.inner.permits(self.cells[cell], slot, &inner_open)
    }

    fn permits_closing(
        &self,
        cell: CellId,
        slot: usize,
        is_open: &dyn Fn(CellId, usize) -> bool,
    ) -> bool {
        let inner_open =
            |inner, inner_slot| self.cell_of(inner).is_some_and(|c| is_open(c, inner_slot));

        self.inner
            .permits_closing(self.cells[cell], slot, &inner_open)
    }

    fn cell_centre(&self, cell: CellId) -> Point2 {
        self.inner.cell_centre(self.cells[cell])
    }

    fn side(&self, cell: CellId, slot: usize) -> Option<(Point2, Point2)> {
        self.inner.side(self.cells[cell], slot)
    }
}
