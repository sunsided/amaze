//! Square grids whose passages may tunnel under straight corridors (weave mazes).

use super::{CellId, Point2, SquareTopology, Topology};
use crate::prelude_alloc::*;

/// A rectangular grid where a passage may also run under a neighbouring cell to the cell
/// beyond it, as in Jamis Buck's weave mazes.
///
/// Slots `0..4` are the orthogonal neighbours of [`SquareTopology`]. Slots `4..8` (north,
/// east, south, west, in that order) tunnel under the neighbour in that direction to the
/// cell two steps away. A tunnel has no polygon side; renderers draw it as an underpass.
///
/// [`Topology::permits`] keeps tunnels readable: a tunnel may only open under a cell that is
/// a straight corridor across it (open on both sides perpendicular to the tunnel, closed
/// along it), and that cell's passages along the tunnel stay closed afterwards. So every
/// cell carries at most one tunnel, always at a clean crossing. [`Topology::permits_closing`]
/// keeps the corridor over a tunnel open for generators that close passages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct WeaveTopology {
    /// The grid of cells.
    square: SquareTopology,
}

impl WeaveTopology {
    /// Offset from an orthogonal slot to its tunnel slot.
    pub const TUNNEL: usize = 4;

    /// Creates a grid with `width` columns and `height` rows.
    #[must_use]
    pub const fn new(width: usize, height: usize) -> Self {
        Self {
            square: SquareTopology::new(width, height),
        }
    }

    /// Returns the underlying grid of cells.
    #[must_use]
    pub const fn square(&self) -> SquareTopology {
        self.square
    }

    /// Returns whether `slot` tunnels under a neighbour.
    #[must_use]
    pub const fn is_tunnel(slot: usize) -> bool {
        slot >= Self::TUNNEL && slot < 2 * Self::TUNNEL
    }

    /// Returns the cell a tunnel through `slot` of `cell` passes under, if both it and the
    /// far end exist.
    #[must_use]
    pub fn tunnelled_cell(&self, cell: CellId, slot: usize) -> Option<CellId> {
        let direction = slot
            .checked_sub(Self::TUNNEL)
            .filter(|&d| d < Self::TUNNEL)?;
        let middle = self.square.neighbour(cell, direction)?;
        self.square.neighbour(middle, direction)?;

        Some(middle)
    }

    /// Returns whether a tunnel runs under `cell` along the axis of the orthogonal `slot`.
    fn has_tunnel_along(
        &self,
        cell: CellId,
        slot: usize,
        is_open: &dyn Fn(CellId, usize) -> bool,
    ) -> bool {
        // Look from the cell before `cell` on that axis, tunnelling forwards.
        let forward = if slot.is_multiple_of(2) {
            SquareTopology::SOUTH
        } else {
            SquareTopology::EAST
        };
        let backward = (forward + 2) % 4;

        self.square
            .neighbour(cell, backward)
            .is_some_and(|before| is_open(before, forward + Self::TUNNEL))
    }

    /// Returns whether `middle` is a straight corridor across a tunnel along `direction`:
    /// open on both perpendicular sides, closed along the tunnel.
    fn is_crossing_corridor(
        middle: CellId,
        direction: usize,
        is_open: &dyn Fn(CellId, usize) -> bool,
    ) -> bool {
        let (across_a, across_b) = ((direction + 1) % 4, (direction + 3) % 4);
        let (along_a, along_b) = (direction, (direction + 2) % 4);

        is_open(middle, across_a)
            && is_open(middle, across_b)
            && !is_open(middle, along_a)
            && !is_open(middle, along_b)
    }
}

impl Topology for WeaveTopology {
    fn cell_count(&self) -> usize {
        self.square.cell_count()
    }

    fn slot_count(&self, _cell: CellId) -> usize {
        2 * Self::TUNNEL
    }

    fn neighbour(&self, cell: CellId, slot: usize) -> Option<CellId> {
        if Self::is_tunnel(slot) {
            let middle = self.tunnelled_cell(cell, slot)?;
            return self.square.neighbour(middle, slot - Self::TUNNEL);
        }

        self.square.neighbour(cell, slot)
    }

    fn cell_polygon(&self, cell: CellId) -> Vec<Point2> {
        self.square.cell_polygon(cell)
    }

    fn opposite_slot(&self, cell: CellId, slot: usize) -> Option<usize> {
        self.neighbour(cell, slot)?;

        Some(if Self::is_tunnel(slot) {
            (slot - Self::TUNNEL + 2) % 4 + Self::TUNNEL
        } else {
            (slot + 2) % 4
        })
    }

    fn permits_closing(
        &self,
        cell: CellId,
        slot: usize,
        is_open: &dyn Fn(CellId, usize) -> bool,
    ) -> bool {
        if Self::is_tunnel(slot) {
            return true;
        }

        // A corridor side of a cell with a tunnel underneath must stay open.
        let across = (slot + 1) % 4;
        let Some(other) = self.square.neighbour(cell, slot) else {
            return true;
        };

        !self.has_tunnel_along(cell, across, is_open)
            && !self.has_tunnel_along(other, across, is_open)
    }

    fn permits(&self, cell: CellId, slot: usize, is_open: &dyn Fn(CellId, usize) -> bool) -> bool {
        if let Some(middle) = self.tunnelled_cell(cell, slot) {
            return Self::is_crossing_corridor(middle, slot - Self::TUNNEL, is_open);
        }

        let Some(other) = self.square.neighbour(cell, slot) else {
            return false;
        };

        !self.has_tunnel_along(cell, slot, is_open) && !self.has_tunnel_along(other, slot, is_open)
    }
}
