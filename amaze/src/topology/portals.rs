//! Extra links between distant cells of any topology.

use super::{CellId, Point2, Topology};
use crate::prelude_alloc::*;

/// Adds portals to the topology `T`: extra two-way links between cells that need not be
/// adjacent.
///
/// Every cell keeps its slots from `T`; each portal at the cell adds one slot after them, in
/// the order the portals were given. Portal slots have no polygon side and never cross
/// anything, so renderers draw them as markers.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Portals<T> {
    /// The topology the portals are added to.
    inner: T,
    /// The portals as pairs of cell ids.
    links: Vec<(CellId, CellId)>,
    /// For every cell, the indices into `links` of its portals, in slot order.
    by_cell: Vec<Vec<usize>>,
}

impl<T: Topology> Portals<T> {
    /// Adds the portals `links` to `inner`.
    ///
    /// # Panics
    ///
    /// Panics when a portal names a cell outside `inner` or links a cell to itself.
    #[must_use]
    pub fn new(inner: T, links: Vec<(CellId, CellId)>) -> Self {
        let mut by_cell = vec![Vec::new(); inner.cell_count()];
        for (index, &(a, b)) in links.iter().enumerate() {
            assert!(a != b, "portal links cell {a} to itself");
            assert!(
                a < by_cell.len() && b < by_cell.len(),
                "portal ({a}, {b}) leaves the grid"
            );
            by_cell[a].push(index);
            by_cell[b].push(index);
        }

        Self {
            inner,
            links,
            by_cell,
        }
    }

    /// Returns the topology the portals are added to.
    #[must_use]
    pub const fn inner(&self) -> &T {
        &self.inner
    }

    /// Returns the portals as pairs of cell ids.
    #[must_use]
    pub fn links(&self) -> &[(CellId, CellId)] {
        &self.links
    }

    /// Returns the portal behind `slot` of `cell` as an index into [`Self::links`], or `None`
    /// for a slot of the inner topology or past the last portal.
    fn portal(&self, cell: CellId, slot: usize) -> Option<usize> {
        let index = slot.checked_sub(self.inner.slot_count(cell))?;

        self.by_cell[cell].get(index).copied()
    }
}

impl<T: Topology> Topology for Portals<T> {
    fn cell_count(&self) -> usize {
        self.inner.cell_count()
    }

    fn slot_count(&self, cell: CellId) -> usize {
        self.inner.slot_count(cell) + self.by_cell[cell].len()
    }

    fn neighbour(&self, cell: CellId, slot: usize) -> Option<CellId> {
        if slot < self.inner.slot_count(cell) {
            return self.inner.neighbour(cell, slot);
        }

        let (a, b) = self.links[self.portal(cell, slot)?];

        Some(if a == cell { b } else { a })
    }

    fn cell_polygon(&self, cell: CellId) -> Vec<Point2> {
        self.inner.cell_polygon(cell)
    }

    fn opposite_slot(&self, cell: CellId, slot: usize) -> Option<usize> {
        if slot < self.inner.slot_count(cell) {
            return self.inner.opposite_slot(cell, slot);
        }

        let portal = self.portal(cell, slot)?;
        let other = self.neighbour(cell, slot)?;
        let position = self.by_cell[other].iter().position(|&p| p == portal)?;

        Some(self.inner.slot_count(other) + position)
    }

    fn crossing(&self, cell: CellId, slot: usize) -> Option<(CellId, usize)> {
        (slot < self.inner.slot_count(cell))
            .then(|| self.inner.crossing(cell, slot))
            .flatten()
    }

    fn permits(&self, cell: CellId, slot: usize, is_open: &dyn Fn(CellId, usize) -> bool) -> bool {
        slot >= self.inner.slot_count(cell) || self.inner.permits(cell, slot, is_open)
    }

    fn permits_closing(
        &self,
        cell: CellId,
        slot: usize,
        is_open: &dyn Fn(CellId, usize) -> bool,
    ) -> bool {
        slot >= self.inner.slot_count(cell) || self.inner.permits_closing(cell, slot, is_open)
    }

    fn cell_centre(&self, cell: CellId) -> Point2 {
        self.inner.cell_centre(cell)
    }

    fn side(&self, cell: CellId, slot: usize) -> Option<(Point2, Point2)> {
        (slot < self.inner.slot_count(cell))
            .then(|| self.inner.side(cell, slot))
            .flatten()
    }
}
