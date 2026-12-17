//! Stacks of another topology's grid: 3D mazes and multi-floor levels.

use super::{CellId, Point2, Topology};
use crate::prelude_alloc::*;

/// Stacks `levels` copies of the topology `T` and links each cell to the same cell one level
/// up and down, like stairs.
///
/// Cell `base` of level `level` has id `level * base_count + base`. Every cell keeps the
/// slots of its base cell, then gets two more: up (`level + 1`) and down (`level - 1`),
/// without a neighbour on the top and bottom levels. Polygons are those of the base cell on
/// every level, and up and down have no side, so renderers show one level at a time with
/// stair markers (see [`Layered::level`]).
///
/// The two extra slots count against [`MAX_SLOTS`](super::MAX_SLOTS), so base cells may have
/// at most `MAX_SLOTS - 2` slots; [`PassageGrid::new`](super::PassageGrid::new) checks this.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Layered<T> {
    /// The grid of every level.
    base: T,
    /// Number of levels.
    levels: usize,
}

impl<T: Topology> Layered<T> {
    /// Stacks `levels` copies of `base`.
    #[must_use]
    pub const fn new(base: T, levels: usize) -> Self {
        Self { base, levels }
    }

    /// Returns the grid of every level.
    #[must_use]
    pub const fn base(&self) -> &T {
        &self.base
    }

    /// Returns the number of levels.
    #[must_use]
    pub const fn levels(&self) -> usize {
        self.levels
    }

    /// Returns the level of `cell`, counting from the bottom level `0`.
    #[must_use]
    pub fn level(&self, cell: CellId) -> usize {
        cell / self.base.cell_count()
    }

    /// Returns the cell of the base grid that `cell` stacks.
    #[must_use]
    pub fn base_cell(&self, cell: CellId) -> CellId {
        cell % self.base.cell_count()
    }

    /// Returns the cell stacking `base_cell` on `level`, or `None` when either lies outside
    /// the stack.
    #[must_use]
    pub fn cell_at(&self, level: usize, base_cell: CellId) -> Option<CellId> {
        let base_count = self.base.cell_count();

        (level < self.levels && base_cell < base_count).then(|| level * base_count + base_cell)
    }

    /// Returns the slot leading one level up from `cell`; the slot after it leads down.
    #[must_use]
    pub fn up_slot(&self, cell: CellId) -> usize {
        self.base.slot_count(self.base_cell(cell))
    }
}

impl<T: Topology> Topology for Layered<T> {
    fn cell_count(&self) -> usize {
        self.base.cell_count() * self.levels
    }

    fn slot_count(&self, cell: CellId) -> usize {
        self.up_slot(cell) + 2
    }

    fn neighbour(&self, cell: CellId, slot: usize) -> Option<CellId> {
        let (level, base) = (self.level(cell), self.base_cell(cell));
        let up = self.up_slot(cell);

        match slot.checked_sub(up) {
            None => self.cell_at(level, self.base.neighbour(base, slot)?),
            Some(0) => self.cell_at(level + 1, base),
            Some(1) => self.cell_at(level.checked_sub(1)?, base),
            Some(_) => None,
        }
    }

    fn cell_polygon(&self, cell: CellId) -> Vec<Point2> {
        self.base.cell_polygon(self.base_cell(cell))
    }

    fn opposite_slot(&self, cell: CellId, slot: usize) -> Option<usize> {
        let up = self.up_slot(cell);
        let other = self.neighbour(cell, slot)?;

        match slot.checked_sub(up) {
            None => self.base.opposite_slot(self.base_cell(cell), slot),
            Some(0) => Some(self.up_slot(other) + 1),
            _ => Some(self.up_slot(other)),
        }
    }

    fn crossing(&self, cell: CellId, slot: usize) -> Option<(CellId, usize)> {
        if slot >= self.up_slot(cell) {
            return None;
        }

        let (other, other_slot) = self.base.crossing(self.base_cell(cell), slot)?;

        Some((self.cell_at(self.level(cell), other)?, other_slot))
    }

    fn permits(&self, cell: CellId, slot: usize, is_open: &dyn Fn(CellId, usize) -> bool) -> bool {
        if slot >= self.up_slot(cell) {
            return true;
        }

        let level = self.level(cell);
        let level_open = |base, base_slot| {
            self.cell_at(level, base)
                .is_some_and(|other| is_open(other, base_slot))
        };

        self.base.permits(self.base_cell(cell), slot, &level_open)
    }

    fn permits_closing(
        &self,
        cell: CellId,
        slot: usize,
        is_open: &dyn Fn(CellId, usize) -> bool,
    ) -> bool {
        if slot >= self.up_slot(cell) {
            return true;
        }

        let level = self.level(cell);
        let level_open = |base, base_slot| {
            self.cell_at(level, base)
                .is_some_and(|other| is_open(other, base_slot))
        };

        self.base
            .permits_closing(self.base_cell(cell), slot, &level_open)
    }

    fn cell_centre(&self, cell: CellId) -> Point2 {
        self.base.cell_centre(self.base_cell(cell))
    }

    fn side(&self, cell: CellId, slot: usize) -> Option<(Point2, Point2)> {
        if slot >= self.up_slot(cell) {
            return None;
        }

        self.base.side(self.base_cell(cell), slot)
    }
}
