//! The Cairo pentagonal tiling as a 5-connected [`Topology`].

use super::square::index_as_f32;
use super::{CellId, Point2, Topology};
use crate::prelude_alloc::*;

/// Half the length of the segment through each lattice square, `(√7 - 1) / 6`, which makes
/// every pentagon side equally long (`2 * SEGMENT_HALF`).
const SEGMENT_HALF: f32 = 0.274_291_9;

/// A side of a lattice square.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    /// The top side.
    North,
    /// The right side.
    East,
    /// The bottom side.
    South,
    /// The left side.
    West,
}

/// An interior edge of the square lattice, which is one pentagon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edge {
    /// The edge at `x` between squares `(x - 1, y)` and `(x, y)`.
    Vertical {
        /// Column of the lattice line, `1..width`.
        x: usize,
        /// Row of the squares on both sides.
        y: usize,
    },
    /// The edge at `y` between squares `(x, y - 1)` and `(x, y)`.
    Horizontal {
        /// Column of the squares on both sides.
        x: usize,
        /// Row of the lattice line, `1..height`.
        y: usize,
    },
}

/// The two lattice squares a pentagon spans and the square sides behind its slots.
#[derive(Debug, Clone, Copy)]
struct Layout {
    /// The left (vertical edge) or upper (horizontal edge) square.
    a: (usize, usize),
    /// The right or lower square.
    b: (usize, usize),
    /// Whether square `a` has a horizontal segment.
    a_horizontal: bool,
    /// For each slot, whether it lies in square `b` (else `a`) and on which side.
    sides: [(bool, Side); 5],
}

/// A Cairo tiling of congruent pentagons, built on a `width` × `height` lattice of squares.
///
/// Every square holds a short segment through its centre, horizontal where `x + y` is even
/// and vertical otherwise; its ends join the two nearest corners. That cuts each square into
/// two triangles and two trapezoids, and each interior lattice edge joins a triangle and a
/// trapezoid into one pentagon. Every pentagon has five neighbours, fewer on the border.
///
/// A lattice only one square wide or high falls apart into pairs of pentagons; use at least
/// two squares in each direction for a connected grid.
///
/// Cell ids: the `(width - 1) × height` vertical edges first, row-major, then the
/// `width × (height - 1)` horizontal edges, row-major. Slots follow the polygon sides
/// clockwise (y-down), starting at the top end of a vertical edge or the left end of a
/// horizontal one. Layout unit: one lattice square.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CairoTopology {
    /// Number of lattice squares per row.
    width: usize,
    /// Number of lattice square rows.
    height: usize,
}

impl CairoTopology {
    /// Creates a tiling on a lattice of `width` × `height` squares.
    #[must_use]
    pub const fn new(width: usize, height: usize) -> Self {
        Self { width, height }
    }

    /// Returns the number of lattice squares per row.
    #[must_use]
    pub const fn width(&self) -> usize {
        self.width
    }

    /// Returns the number of lattice square rows.
    #[must_use]
    pub const fn height(&self) -> usize {
        self.height
    }

    /// Returns the number of pentagons on vertical lattice edges.
    const fn vertical_count(&self) -> usize {
        self.width.saturating_sub(1) * self.height
    }

    /// Decodes a cell id, which must be valid.
    const fn decode(&self, cell: CellId) -> Edge {
        if cell < self.vertical_count() {
            let columns = self.width - 1;
            Edge::Vertical {
                x: cell % columns + 1,
                y: cell / columns,
            }
        } else {
            let index = cell - self.vertical_count();
            Edge::Horizontal {
                x: index % self.width,
                y: index / self.width + 1,
            }
        }
    }

    /// Returns the pentagon on `side` of square `(x, y)`, or `None` on the lattice border.
    fn edge(&self, x: usize, y: usize, side: Side) -> Option<CellId> {
        let vertical = |line: usize| {
            (1..self.width)
                .contains(&line)
                .then(|| y * (self.width - 1) + line - 1)
        };
        let horizontal = |line: usize| {
            (1..self.height)
                .contains(&line)
                .then(|| self.vertical_count() + (line - 1) * self.width + x)
        };

        match side {
            Side::North => horizontal(y),
            Side::South => horizontal(y + 1),
            Side::West => vertical(x),
            Side::East => vertical(x + 1),
        }
    }

    /// Returns the squares of the pentagon on `edge` and the square sides behind its slots.
    fn layout(edge: Edge) -> Layout {
        use Side::{East, North, South, West};

        let (a, b) = match edge {
            Edge::Vertical { x, y } => ((x - 1, y), (x, y)),
            Edge::Horizontal { x, y } => ((x, y - 1), (x, y)),
        };
        let a_horizontal = (a.0 + a.1) % 2 == 0;

        // `false` picks square `a`, `true` square `b`.
        let sides = match (edge, a_horizontal) {
            (Edge::Vertical { .. }, true) => [
                (true, North),
                (true, East),
                (true, South),
                (false, South),
                (false, North),
            ],
            (Edge::Vertical { .. }, false) => [
                (true, North),
                (true, South),
                (false, South),
                (false, West),
                (false, North),
            ],
            (Edge::Horizontal { .. }, true) => [
                (false, West),
                (false, North),
                (false, East),
                (true, East),
                (true, West),
            ],
            (Edge::Horizontal { .. }, false) => [
                (false, West),
                (false, East),
                (true, East),
                (true, South),
                (true, West),
            ],
        };

        Layout {
            a,
            b,
            a_horizontal,
            sides,
        }
    }
}

/// Returns the point at `(dx, dy)` within the lattice square `(x, y)`.
fn at((x, y): (usize, usize), dx: f32, dy: f32) -> Point2 {
    Point2::new(index_as_f32(x) + dx, index_as_f32(y) + dy)
}

impl Topology for CairoTopology {
    fn cell_count(&self) -> usize {
        self.vertical_count() + self.width * self.height.saturating_sub(1)
    }

    fn slot_count(&self, _cell: CellId) -> usize {
        5
    }

    fn neighbour(&self, cell: CellId, slot: usize) -> Option<CellId> {
        let Layout { a, b, sides, .. } = Self::layout(self.decode(cell));
        let &(in_b, side) = sides.get(slot)?;
        let (x, y) = if in_b { b } else { a };

        self.edge(x, y, side)
    }

    fn cell_polygon(&self, cell: CellId) -> Vec<Point2> {
        let edge = self.decode(cell);
        let Layout {
            a, b, a_horizontal, ..
        } = Self::layout(edge);
        let (low, high) = (0.5 - SEGMENT_HALF, 0.5 + SEGMENT_HALF);

        match (edge, a_horizontal) {
            (Edge::Vertical { .. }, true) => vec![
                at(b, 0.0, 0.0),
                at(b, 0.5, low),
                at(b, 0.5, high),
                at(b, 0.0, 1.0),
                at(a, high, 0.5),
            ],
            (Edge::Vertical { .. }, false) => vec![
                at(b, 0.0, 0.0),
                at(b, low, 0.5),
                at(b, 0.0, 1.0),
                at(a, 0.5, high),
                at(a, 0.5, low),
            ],
            (Edge::Horizontal { .. }, true) => vec![
                at(a, 0.0, 1.0),
                at(a, low, 0.5),
                at(a, high, 0.5),
                at(a, 1.0, 1.0),
                at(b, 0.5, low),
            ],
            (Edge::Horizontal { .. }, false) => vec![
                at(a, 0.0, 1.0),
                at(a, 0.5, high),
                at(a, 1.0, 1.0),
                at(b, high, 0.5),
                at(b, low, 0.5),
            ],
        }
    }
}
