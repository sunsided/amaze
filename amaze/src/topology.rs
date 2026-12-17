//! Grid topologies described as neighbour graphs.
//!
//! A [`Topology`] numbers its cells densely from `0` to [`Topology::cell_count`] and gives
//! every cell a fixed list of neighbour *slots*. For planar grids slot `i` is side `i` of the
//! cell polygon returned by [`Topology::cell_polygon`], so renderers can draw a wall for every
//! closed slot without knowing the grid type. A slot may have no neighbour (the grid
//! boundary); its side is then always a wall.
//!
//! [`PassageGrid`] stores which slots are open on top of any topology. Generators written
//! against [`Topology`] and [`PassageGrid`] work on every grid type, square ([`SquareTopology`])
//! and hexagonal ([`HexTopology`]) today, and any grid that implements the trait later.
//!
//! ```mermaid
//! flowchart LR
//!     T[Topology] -->|cells, slots, polygons| P[PassageGrid]
//!     S[SquareTopology] --> T
//!     H[HexTopology] --> T
//!     S8[Square8Topology] --> T
//!     D[TriangleTopology] --> T
//!     PL[PolarTopology] --> T
//!     C[CairoTopology] --> T
//!     W[WrappedSquareTopology] --> T
//!     PO["Portals&lt;T&gt;"] --> T
//!     M["Masked&lt;T&gt;"] --> T
//!     L["Layered&lt;T&gt;"] --> T
//!     WV[WeaveTopology] --> T
//!     ME[MeshTopology] --> T
//!     O[OctagonSquareTopology] --> T
//!     P <-->|From| W4[Wall4Grid]
//!     P <-->|From| W6[Wall6Grid]
//! ```
//!
//! # Examples
//!
//! ```
//! use amaze::topology::{PassageGrid, SquareTopology, Topology};
//!
//! let mut grid = PassageGrid::new(SquareTopology::new(3, 2));
//! for cell in 1..grid.topology().cell_count() {
//!     let left = cell - 1;
//!     if grid.topology().neighbours(cell).any(|n| n == left) {
//!         grid.open_passage(left, cell);
//!     }
//! }
//!
//! assert_eq!(grid.passage_count(), 4);
//! assert!(!grid.is_connected());
//! ```

use crate::prelude_alloc::*;
mod cairo;
mod components;
mod cube;
mod hex;
mod hyperbolic;
mod layered;
mod masked;
mod mesh;
mod octagon_square;
mod passage_grid;
mod polar;
mod portals;
mod square;
mod square8;
mod triangle;
mod weave;
mod wrapped;

pub use cairo::CairoTopology;
pub use components::component_labels;
pub use cube::CubeTopology;
pub use hex::HexTopology;
pub use hyperbolic::HyperbolicTopology;
pub use layered::Layered;
pub use masked::Masked;
pub use mesh::MeshTopology;
pub use octagon_square::OctagonSquareTopology;
pub use passage_grid::PassageGrid;
pub use polar::PolarTopology;
pub use portals::Portals;
pub use square::SquareTopology;
pub use square8::Square8Topology;
pub use triangle::TriangleTopology;
pub use weave::WeaveTopology;
pub use wrapped::{Wrap, WrappedSquareTopology};

use core::ops::Range;

/// Dense identifier of a cell within one [`Topology`], in `0..cell_count()`.
pub type CellId = usize;

/// The largest number of neighbour slots a cell may have.
///
/// [`PassageGrid`] stores the open slots of a cell as bits of a `u32`.
pub const MAX_SLOTS: usize = 32;

/// A point in layout space.
///
/// Layout space is y-down (screen orientation). Its unit is chosen by each topology, for
/// example one cell edge for [`SquareTopology`] and one circumradius for [`HexTopology`].
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point2 {
    /// Horizontal coordinate, growing to the right.
    pub x: f32,
    /// Vertical coordinate, growing downwards.
    pub y: f32,
}

impl Point2 {
    /// Creates a point from its coordinates.
    #[must_use]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// A grid described as a graph of cells with numbered neighbour slots.
///
/// Implementors provide the four required methods; everything else has a default
/// implementation in terms of them.
///
/// # Invariants
///
/// - Neighbourhood is symmetric: if `neighbour(a, s) == Some(b)`, then `b` has a slot leading
///   back to `a`, which [`Topology::opposite_slot`] returns.
/// - For planar grids, slot `i` corresponds to the polygon side from vertex `i` to vertex
///   `i + 1` (wrapping), and neighbouring cells share that side.
/// - [`Topology::slot_count`] never exceeds [`MAX_SLOTS`].
pub trait Topology {
    /// Returns the number of cells. Cell ids are `0..cell_count()`.
    fn cell_count(&self) -> usize;

    /// Returns the number of neighbour slots of `cell`, including slots on the boundary
    /// that have no neighbour.
    fn slot_count(&self, cell: CellId) -> usize;

    /// Returns the cell across `slot` of `cell`, or `None` when the slot lies on the
    /// boundary.
    fn neighbour(&self, cell: CellId, slot: usize) -> Option<CellId>;

    /// Returns the polygon of `cell` in layout space, clockwise in y-down coordinates.
    ///
    /// Side `i` runs from vertex `i` to vertex `i + 1` (wrapping) and belongs to slot `i`.
    fn cell_polygon(&self, cell: CellId) -> Vec<Point2>;

    /// Returns all cell ids.
    fn cells(&self) -> Range<CellId> {
        0..self.cell_count()
    }

    /// Iterates over all neighbours of `cell`, in slot order.
    fn neighbours(&self, cell: CellId) -> impl Iterator<Item = CellId> + '_ {
        (0..self.slot_count(cell)).filter_map(move |slot| self.neighbour(cell, slot))
    }

    /// Iterates over `(slot, neighbour)` pairs of `cell`, in slot order, skipping boundary
    /// slots.
    fn neighbour_slots(&self, cell: CellId) -> impl Iterator<Item = (usize, CellId)> + '_ {
        (0..self.slot_count(cell))
            .filter_map(move |slot| self.neighbour(cell, slot).map(|n| (slot, n)))
    }

    /// Returns the slot of `from` that leads to `to`, or `None` when they are not adjacent.
    fn slot_towards(&self, from: CellId, to: CellId) -> Option<usize> {
        (0..self.slot_count(from)).find(|&slot| self.neighbour(from, slot) == Some(to))
    }

    /// Returns the slot of the neighbour across `slot` that leads back to `cell`.
    ///
    /// Returns `None` when `slot` lies on the boundary. Topologies where two slots of one
    /// cell reach the same neighbour (small wrapped grids) must override this.
    fn opposite_slot(&self, cell: CellId, slot: usize) -> Option<usize> {
        let other = self.neighbour(cell, slot)?;
        self.slot_towards(other, cell)
    }

    /// Returns the passage that would cross the passage through `slot` of `cell`, as
    /// `(cell, slot)`, or `None` when nothing can cross it.
    ///
    /// Only grids with diagonal passages, such as [`Square8Topology`], have crossings. Two
    /// crossing passages must never both be open; [`PassageGrid::can_open`] checks this and
    /// every generic generator respects it.
    fn crossing(&self, cell: CellId, slot: usize) -> Option<(CellId, usize)> {
        let _ = (cell, slot);
        None
    }

    /// Returns whether the passage through `slot` of `cell` may open, given which passages
    /// are open now (`is_open(cell, slot)`).
    ///
    /// The default forbids opening a passage whose [`crossing`](Topology::crossing) is open.
    /// Grids with richer rules, such as [`WeaveTopology`]'s tunnels, override it.
    /// [`PassageGrid::can_open`] asks this and every generic generator respects it.
    fn permits(&self, cell: CellId, slot: usize, is_open: &dyn Fn(CellId, usize) -> bool) -> bool {
        self.crossing(cell, slot)
            .is_none_or(|(other, other_slot)| !is_open(other, other_slot))
    }

    /// Returns whether the open passage through `slot` of `cell` may close again, given which
    /// passages are open now. Only generators that close passages (such as Origin Shift)
    /// ask this.
    ///
    /// The default always permits it. [`WeaveTopology`] keeps the corridor over a tunnel
    /// open.
    fn permits_closing(
        &self,
        cell: CellId,
        slot: usize,
        is_open: &dyn Fn(CellId, usize) -> bool,
    ) -> bool {
        let _ = (cell, slot, is_open);
        true
    }

    /// Returns the centroid of the vertices of the polygon of `cell`.
    fn cell_centre(&self, cell: CellId) -> Point2 {
        let polygon = self.cell_polygon(cell);
        let (sx, sy) = polygon
            .iter()
            .fold((0.0, 0.0), |(sx, sy), p| (sx + p.x, sy + p.y));
        let n = polygon_len_as_f32(polygon.len());

        Point2::new(sx / n, sy / n)
    }

    /// Returns the polygon side belonging to `slot` of `cell`, or `None` when the slot has
    /// no side (a non-planar link such as stairs or a portal).
    fn side(&self, cell: CellId, slot: usize) -> Option<(Point2, Point2)> {
        let polygon = self.cell_polygon(cell);
        let start = *polygon.get(slot)?;
        let end = polygon[(slot + 1) % polygon.len()];

        Some((start, end))
    }
}

/// Converts a polygon vertex count to `f32` for averaging.
///
/// # Panics
///
/// Panics when the polygon is empty, which no topology may produce.
fn polygon_len_as_f32(len: usize) -> f32 {
    assert!(len > 0, "cell polygons are never empty");
    let len = u16::try_from(len).expect("cell polygons have at most MAX_SLOTS vertices");

    f32::from(len)
}

#[cfg(test)]
mod tests;
