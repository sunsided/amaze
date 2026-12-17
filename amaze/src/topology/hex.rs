//! The axial hexagonal 6-connected grid as a [`Topology`].

use super::square::index_as_f32;
use super::{CellId, Point2, Topology};
use crate::direction6::Direction6;
use crate::hex_coord::HexCoord;
use crate::prelude_alloc::*;

/// `√3`, the width of a pointy-top hexagon with circumradius 1.
const SQRT_3: f32 = 1.732_050_8;

/// A `width` × `height` parallelogram of pointy-top hexagons in axial coordinates.
///
/// Cell ids are row-major (`r * width + q`), matching [`crate::preamble::Wall6Grid`]. Slots
/// run clockwise from the east, in the order of the polygon sides: east, south-east,
/// south-west, west, north-west, north-east (see [`HexTopology::direction`]).
///
/// Layout unit: one circumradius. Row `r` is shifted right by half a hexagon per row, so the
/// grid forms a parallelogram, the same layout the GUI draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct HexTopology {
    /// Number of cells per row (`q` axis).
    width: usize,
    /// Number of rows (`r` axis).
    height: usize,
}

/// Directions of the six slots, clockwise from the east in y-down layout space.
const SLOT_DIRECTIONS: [Direction6; 6] = [
    Direction6::EAST,
    Direction6::SE,
    Direction6::SW,
    Direction6::WEST,
    Direction6::NW,
    Direction6::NE,
];

/// Unit-circle offsets of the six polygon vertices, clockwise from the upper-right one.
///
/// Vertex `i` sits at angle `60° · i − 30°`, so side `i` faces the neighbour of slot `i`.
const VERTEX_OFFSETS: [(f32, f32); 6] = [
    (SQRT_3 / 2.0, -0.5),
    (SQRT_3 / 2.0, 0.5),
    (0.0, 1.0),
    (-SQRT_3 / 2.0, 0.5),
    (-SQRT_3 / 2.0, -0.5),
    (0.0, -1.0),
];

impl HexTopology {
    /// Creates a grid with `width` cells per row and `height` rows.
    #[must_use]
    pub const fn new(width: usize, height: usize) -> Self {
        Self { width, height }
    }

    /// Returns the number of cells per row.
    #[must_use]
    pub const fn width(&self) -> usize {
        self.width
    }

    /// Returns the number of rows.
    #[must_use]
    pub const fn height(&self) -> usize {
        self.height
    }

    /// Returns the axial coordinates of `cell`.
    ///
    /// `cell` must be a valid id (below [`Topology::cell_count`]); grids without cells have
    /// no valid ids.
    ///
    /// # Panics
    ///
    /// Panics when the grid has zero width or is too large for `isize` coordinates.
    #[must_use]
    pub fn coord(&self, cell: CellId) -> HexCoord {
        let q = isize::try_from(cell % self.width).expect("grid fits isize coordinates");
        let r = isize::try_from(cell / self.width).expect("grid fits isize coordinates");

        HexCoord::new(q, r)
    }

    /// Returns the id of the cell at `coord`, or `None` when it lies outside the grid.
    #[must_use]
    pub fn cell_at(&self, coord: HexCoord) -> Option<CellId> {
        let q = usize::try_from(coord.q).ok()?;
        let r = usize::try_from(coord.r).ok()?;

        (q < self.width && r < self.height).then_some(r * self.width + q)
    }

    /// Returns the direction that `slot` points to.
    ///
    /// # Panics
    ///
    /// Panics when `slot` is not below 6.
    #[must_use]
    pub const fn direction(slot: usize) -> Direction6 {
        SLOT_DIRECTIONS[slot]
    }

    /// Returns the slot pointing in `direction`, or `None` unless it is a single direction.
    #[must_use]
    pub fn slot(direction: Direction6) -> Option<usize> {
        SLOT_DIRECTIONS.iter().position(|&d| d == direction)
    }

    /// Returns the centre of the cell at axial `(q, r)` in layout space.
    fn centre(q: usize, r: usize) -> Point2 {
        let (q, r) = (index_as_f32(q), index_as_f32(r));

        Point2::new(SQRT_3 * (q + r / 2.0) + SQRT_3 / 2.0, 1.5 * r + 1.0)
    }
}

impl Topology for HexTopology {
    fn cell_count(&self) -> usize {
        self.width * self.height
    }

    fn slot_count(&self, _cell: CellId) -> usize {
        6
    }

    fn neighbour(&self, cell: CellId, slot: usize) -> Option<CellId> {
        let direction = *SLOT_DIRECTIONS.get(slot)?;

        self.cell_at(self.coord(cell).neighbor(direction))
    }

    fn cell_polygon(&self, cell: CellId) -> Vec<Point2> {
        let centre = Self::centre(cell % self.width, cell / self.width);

        VERTEX_OFFSETS
            .iter()
            .map(|&(dx, dy)| Point2::new(centre.x + dx, centre.y + dy))
            .collect()
    }

    fn opposite_slot(&self, cell: CellId, slot: usize) -> Option<usize> {
        self.neighbour(cell, slot)?;
        Some((slot + 3) % 6)
    }
}
