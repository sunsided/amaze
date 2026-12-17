//! The truncated square tiling (Pullen's "upsilon" mazes) as a [`Topology`].

use super::square::index_as_f32;
use super::{CellId, Point2, Topology};
use crate::prelude_alloc::*;

/// Half the width of a regular octagon with unit edges: `(1 + √2) / 2`.
const HALF_OCTAGON: f32 = 1.207_106_8;

/// Half the diagonal of a unit square: `√2 / 2`.
const HALF_DIAMOND: f32 = core::f32::consts::FRAC_1_SQRT_2;

/// What kind of cell an id refers to, with its grid position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cell {
    /// The octagon in column `x`, row `y`.
    Octagon {
        /// Column of the octagon.
        x: usize,
        /// Row of the octagon.
        y: usize,
    },
    /// The square in the gap south-east of octagon `(x, y)`.
    Square {
        /// Column of the octagon north-west of the square.
        x: usize,
        /// Row of the octagon north-west of the square.
        y: usize,
    },
}

/// A `width` × `height` grid of regular octagons with small squares in the gaps between
/// every four of them.
///
/// Octagons have eight slots, clockwise from the top side: north, north-east, east,
/// south-east, south, south-west, west, north-west. Orthogonal slots lead to octagons and
/// diagonal slots to squares. Squares are rotated by 45° and have four slots, clockwise from
/// their upper-right side: north-east, south-east, south-west, north-west, all leading to
/// octagons.
///
/// Cell ids: octagons first, row-major (`y * width + x`), then the `(width - 1) ×
/// (height - 1)` squares, row-major by the octagon north-west of them.
///
/// Layout unit: one polygon edge. Octagon `(x, y)` is centred at
/// `((1 + √2)(x + ½), (1 + √2)(y + ½))`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct OctagonSquareTopology {
    /// Number of octagon columns.
    width: usize,
    /// Number of octagon rows.
    height: usize,
}

impl OctagonSquareTopology {
    /// Creates a grid with `width` × `height` octagons.
    #[must_use]
    pub const fn new(width: usize, height: usize) -> Self {
        Self { width, height }
    }

    /// Returns the number of octagon columns.
    #[must_use]
    pub const fn width(&self) -> usize {
        self.width
    }

    /// Returns the number of octagon rows.
    #[must_use]
    pub const fn height(&self) -> usize {
        self.height
    }

    /// Returns the number of octagons; ids below this are octagons.
    #[must_use]
    pub const fn octagon_count(&self) -> usize {
        self.width * self.height
    }

    /// Returns whether `cell` is an octagon (as opposed to a square).
    #[must_use]
    pub const fn is_octagon(&self, cell: CellId) -> bool {
        cell < self.octagon_count()
    }

    /// Returns the number of square columns.
    const fn square_width(&self) -> usize {
        self.width.saturating_sub(1)
    }

    /// Returns the number of square rows.
    const fn square_height(&self) -> usize {
        self.height.saturating_sub(1)
    }

    /// Decodes a cell id, which must be valid.
    const fn decode(&self, cell: CellId) -> Cell {
        if cell < self.octagon_count() {
            Cell::Octagon {
                x: cell % self.width,
                y: cell / self.width,
            }
        } else {
            let index = cell - self.octagon_count();
            Cell::Square {
                x: index % self.square_width(),
                y: index / self.square_width(),
            }
        }
    }

    /// Returns the octagon at `(x + dx, y + dy)`, if inside the grid.
    fn octagon(&self, x: usize, y: usize, dx: isize, dy: isize) -> Option<CellId> {
        let x = x.checked_add_signed(dx)?;
        let y = y.checked_add_signed(dy)?;

        (x < self.width && y < self.height).then_some(y * self.width + x)
    }

    /// Returns the square south-east of octagon `(x + dx, y + dy)`, if inside the grid.
    fn square(&self, x: usize, y: usize, dx: isize, dy: isize) -> Option<CellId> {
        let x = x.checked_add_signed(dx)?;
        let y = y.checked_add_signed(dy)?;

        (x < self.square_width() && y < self.square_height())
            .then_some(self.octagon_count() + y * self.square_width() + x)
    }

    /// Returns the layout centre of the octagon at column `x`, row `y`.
    fn octagon_centre(x: usize, y: usize) -> Point2 {
        let pitch = 2.0 * HALF_OCTAGON;

        Point2::new(
            pitch * index_as_f32(x) + HALF_OCTAGON,
            pitch * index_as_f32(y) + HALF_OCTAGON,
        )
    }
}

impl Topology for OctagonSquareTopology {
    fn cell_count(&self) -> usize {
        self.octagon_count() + self.square_width() * self.square_height()
    }

    fn slot_count(&self, cell: CellId) -> usize {
        if self.is_octagon(cell) { 8 } else { 4 }
    }

    fn neighbour(&self, cell: CellId, slot: usize) -> Option<CellId> {
        match self.decode(cell) {
            Cell::Octagon { x, y } => match slot {
                0 => self.octagon(x, y, 0, -1),
                1 => self.square(x, y, 0, -1),
                2 => self.octagon(x, y, 1, 0),
                3 => self.square(x, y, 0, 0),
                4 => self.octagon(x, y, 0, 1),
                5 => self.square(x, y, -1, 0),
                6 => self.octagon(x, y, -1, 0),
                7 => self.square(x, y, -1, -1),
                _ => None,
            },
            Cell::Square { x, y } => match slot {
                0 => self.octagon(x, y, 1, 0),
                1 => self.octagon(x, y, 1, 1),
                2 => self.octagon(x, y, 0, 1),
                3 => self.octagon(x, y, 0, 0),
                _ => None,
            },
        }
    }

    fn cell_polygon(&self, cell: CellId) -> Vec<Point2> {
        let (centre, offsets): (Point2, &[(f32, f32)]) = match self.decode(cell) {
            Cell::Octagon { x, y } => (
                Self::octagon_centre(x, y),
                &[
                    (-0.5, -HALF_OCTAGON),
                    (0.5, -HALF_OCTAGON),
                    (HALF_OCTAGON, -0.5),
                    (HALF_OCTAGON, 0.5),
                    (0.5, HALF_OCTAGON),
                    (-0.5, HALF_OCTAGON),
                    (-HALF_OCTAGON, 0.5),
                    (-HALF_OCTAGON, -0.5),
                ],
            ),
            Cell::Square { x, y } => {
                let corner = Self::octagon_centre(x, y);
                (
                    Point2::new(corner.x + HALF_OCTAGON, corner.y + HALF_OCTAGON),
                    &[
                        (0.0, -HALF_DIAMOND),
                        (HALF_DIAMOND, 0.0),
                        (0.0, HALF_DIAMOND),
                        (-HALF_DIAMOND, 0.0),
                    ],
                )
            }
        };

        offsets
            .iter()
            .map(|&(dx, dy)| Point2::new(centre.x + dx, centre.y + dy))
            .collect()
    }
}
