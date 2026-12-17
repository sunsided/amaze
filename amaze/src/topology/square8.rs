//! The rectangular 8-connected grid (Pullen's "zeta" mazes) as a [`Topology`].

use super::{CellId, Point2, SquareTopology, Topology};
use crate::grid_coord_2d::GridCoord2D;
use crate::prelude_alloc::*;

/// A `width` × `height` grid of unit squares with passages to all eight neighbours.
///
/// Slots `0..4` are the orthogonal neighbours in the order of [`SquareTopology`] (north, east,
/// south, west) and match the four polygon sides. Slots `4..8` are the diagonals north-east,
/// south-east, south-west and north-west; they have no polygon side, so renderers draw them
/// as corridors between cell centres.
///
/// Every cell has all eight slots; slots that would leave the grid have no neighbour, so
/// border cells have fewer than eight real neighbours.
///
/// Two diagonal passages through the same corner would cross, so [`Topology::crossing`]
/// pairs them up and generators never open both.
///
/// Layout unit: one cell edge, as in [`SquareTopology`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Square8Topology {
    /// The orthogonal grid this one extends with diagonals.
    square: SquareTopology,
}

impl Square8Topology {
    /// Slot of the north-eastern neighbour (`x + 1`, `y - 1`).
    pub const NORTH_EAST: usize = 4;
    /// Slot of the south-eastern neighbour (`x + 1`, `y + 1`).
    pub const SOUTH_EAST: usize = 5;
    /// Slot of the south-western neighbour (`x - 1`, `y + 1`).
    pub const SOUTH_WEST: usize = 6;
    /// Slot of the north-western neighbour (`x - 1`, `y - 1`).
    pub const NORTH_WEST: usize = 7;

    /// Creates a grid with `width` columns and `height` rows.
    #[must_use]
    pub const fn new(width: usize, height: usize) -> Self {
        Self {
            square: SquareTopology::new(width, height),
        }
    }

    /// Returns the number of columns.
    #[must_use]
    pub const fn width(&self) -> usize {
        self.square.width()
    }

    /// Returns the number of rows.
    #[must_use]
    pub const fn height(&self) -> usize {
        self.square.height()
    }

    /// Returns the coordinates of `cell`, which must be a valid id.
    #[must_use]
    pub const fn coord(&self, cell: CellId) -> GridCoord2D {
        self.square.coord(cell)
    }

    /// Returns the id of the cell at `coord`, or `None` when it lies outside the grid.
    #[must_use]
    pub const fn cell_at(&self, coord: GridCoord2D) -> Option<CellId> {
        self.square.cell_at(coord)
    }

    /// Returns whether `slot` is one of the four diagonal slots.
    #[must_use]
    pub const fn is_diagonal(slot: usize) -> bool {
        slot >= Self::NORTH_EAST && slot <= Self::NORTH_WEST
    }

    /// Returns the cell at offset `(dx, dy)` from `cell`, or `None` outside the grid.
    fn offset(&self, cell: CellId, dx: isize, dy: isize) -> Option<CellId> {
        let GridCoord2D { x, y } = self.coord(cell);
        let x = x.checked_add_signed(dx)?;
        let y = y.checked_add_signed(dy)?;

        self.cell_at(GridCoord2D::new(x, y))
    }
}

impl Topology for Square8Topology {
    fn cell_count(&self) -> usize {
        self.square.cell_count()
    }

    fn slot_count(&self, _cell: CellId) -> usize {
        8
    }

    fn neighbour(&self, cell: CellId, slot: usize) -> Option<CellId> {
        match slot {
            0..4 => self.square.neighbour(cell, slot),
            Self::NORTH_EAST => self.offset(cell, 1, -1),
            Self::SOUTH_EAST => self.offset(cell, 1, 1),
            Self::SOUTH_WEST => self.offset(cell, -1, 1),
            Self::NORTH_WEST => self.offset(cell, -1, -1),
            _ => None,
        }
    }

    fn cell_polygon(&self, cell: CellId) -> Vec<Point2> {
        self.square.cell_polygon(cell)
    }

    fn opposite_slot(&self, cell: CellId, slot: usize) -> Option<usize> {
        self.neighbour(cell, slot)?;

        if Self::is_diagonal(slot) {
            Some((slot - Self::NORTH_EAST + 2) % 4 + Self::NORTH_EAST)
        } else {
            Some((slot + 2) % 4)
        }
    }

    fn crossing(&self, cell: CellId, slot: usize) -> Option<(CellId, usize)> {
        self.neighbour(cell, slot)?;

        // The crossing diagonal starts at the horizontal neighbour on the same side and
        // leans the other way.
        let (dx, crossing_slot) = match slot {
            Self::NORTH_EAST => (1, Self::NORTH_WEST),
            Self::SOUTH_EAST => (1, Self::SOUTH_WEST),
            Self::SOUTH_WEST => (-1, Self::SOUTH_EAST),
            Self::NORTH_WEST => (-1, Self::NORTH_EAST),
            _ => return None,
        };

        Some((self.offset(cell, dx, 0)?, crossing_slot))
    }
}
