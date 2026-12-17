//! Square grids whose borders wrap around: tori, Möbius strips and Klein bottles.

use super::{CellId, Point2, SquareTopology, Topology};
use crate::grid_coord_2d::GridCoord2D;
use crate::prelude_alloc::*;

/// How a grid axis behaves when a passage leaves the grid across it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Wrap {
    /// The border is a wall; nothing lies beyond it.
    #[default]
    Bounded,
    /// Leaving one side enters the opposite side at the same position.
    Periodic,
    /// Leaving one side enters the opposite side mirrored along the other axis, as on a
    /// Möbius strip.
    Twisted,
}

/// A rectangular 4-connected grid whose borders wrap according to a [`Wrap`] per axis.
///
/// Slots, ids and polygons match [`SquareTopology`]. A wrapped passage keeps its polygon
/// side, so renderers draw it as a gap in the border on both ends. An axis one cell long
/// never wraps onto the same cell; an axis two cells long joins the two cells twice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct WrappedSquareTopology {
    /// The unwrapped grid.
    square: SquareTopology,
    /// What happens beyond the left and right borders.
    x: Wrap,
    /// What happens beyond the top and bottom borders.
    y: Wrap,
}

impl WrappedSquareTopology {
    /// Creates a `width` × `height` grid with wrap mode `x` on the horizontal axis and `y` on
    /// the vertical axis.
    #[must_use]
    pub const fn new(width: usize, height: usize, x: Wrap, y: Wrap) -> Self {
        Self {
            square: SquareTopology::new(width, height),
            x,
            y,
        }
    }

    /// Creates a torus: both axes wrap periodically.
    #[must_use]
    pub const fn torus(width: usize, height: usize) -> Self {
        Self::new(width, height, Wrap::Periodic, Wrap::Periodic)
    }

    /// Creates a Möbius strip: the left and right borders join with a twist; top and bottom
    /// stay walls.
    #[must_use]
    pub const fn mobius(width: usize, height: usize) -> Self {
        Self::new(width, height, Wrap::Twisted, Wrap::Bounded)
    }

    /// Creates a Klein bottle: left and right join with a twist, top and bottom periodically.
    #[must_use]
    pub const fn klein(width: usize, height: usize) -> Self {
        Self::new(width, height, Wrap::Twisted, Wrap::Periodic)
    }

    /// Returns the underlying unwrapped grid.
    #[must_use]
    pub const fn square(&self) -> SquareTopology {
        self.square
    }

    /// Returns the wrap modes of the horizontal and vertical axes.
    #[must_use]
    pub const fn wraps(&self) -> (Wrap, Wrap) {
        (self.x, self.y)
    }
}

/// Moves `position` by `delta` along an axis of `length` cells under `wrap`.
///
/// Returns the new position and whether the move crossed a twisted border, or `None` when
/// it leaves a bounded axis.
fn step_axis(position: usize, delta: isize, length: usize, wrap: Wrap) -> Option<(usize, bool)> {
    let target = position.checked_add_signed(delta).filter(|&t| t < length);
    if let Some(target) = target {
        return Some((target, false));
    }

    let wrapped = if delta < 0 { length - 1 } else { 0 };
    match wrap {
        Wrap::Bounded => None,
        Wrap::Periodic => Some((wrapped, false)),
        Wrap::Twisted => Some((wrapped, true)),
    }
}

impl Topology for WrappedSquareTopology {
    fn cell_count(&self) -> usize {
        self.square.cell_count()
    }

    fn slot_count(&self, _cell: CellId) -> usize {
        4
    }

    fn neighbour(&self, cell: CellId, slot: usize) -> Option<CellId> {
        let (width, height) = (self.square.width(), self.square.height());
        let GridCoord2D { x, y } = self.square.coord(cell);

        let (x, y) = match slot {
            SquareTopology::NORTH | SquareTopology::SOUTH => {
                let delta = if slot == SquareTopology::NORTH { -1 } else { 1 };
                let (y, twisted) = step_axis(y, delta, height, self.y)?;
                (if twisted { width - 1 - x } else { x }, y)
            }
            SquareTopology::EAST | SquareTopology::WEST => {
                let delta = if slot == SquareTopology::WEST { -1 } else { 1 };
                let (x, twisted) = step_axis(x, delta, width, self.x)?;
                (x, if twisted { height - 1 - y } else { y })
            }
            _ => return None,
        };

        let target = self.square.cell_at(GridCoord2D::new(x, y))?;

        (target != cell).then_some(target)
    }

    fn cell_polygon(&self, cell: CellId) -> Vec<Point2> {
        self.square.cell_polygon(cell)
    }

    fn opposite_slot(&self, cell: CellId, slot: usize) -> Option<usize> {
        self.neighbour(cell, slot)?;

        Some((slot + 2) % 4)
    }
}
