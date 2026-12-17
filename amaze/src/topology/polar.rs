//! Concentric rings of cells (Pullen's "theta" mazes) as a [`Topology`].

use super::square::index_as_f32;
use super::{CellId, MAX_SLOTS, Point2, Topology};
use crate::prelude_alloc::*;
use core::f32::consts::TAU;

/// Number of cells in ring 1, which surrounds the centre cell.
const FIRST_RING_CELLS: usize = 6;

/// Concentric rings around one centre cell, subdivided so cells stay roughly square
/// (Jamis Buck, *Mazes for Programmers*, ch. 7).
///
/// Ring 0 is the centre cell. Ring 1 has six cells; every further ring has as many cells as
/// the ring inside it, or a whole multiple of that (in practice twice as many) once the
/// cells would get wider than they are deep.
///
/// Slots follow the polygon sides clockwise (y-down):
///
/// - centre cell: slot `i` leads to cell `i` of ring 1;
/// - ring cell with `m` outward sides: slots `0..m` lead outward, slot `m` clockwise,
///   slot `m + 1` inward and slot `m + 2` counter-clockwise. Cells of the outermost ring
///   have one outward side (`m = 1`) on the boundary, without a neighbour.
///
/// Cell ids run ring by ring from the centre, clockwise from angle 0 (pointing east) in each
/// ring. Layout unit: one ring; the centre cell has radius 1 and the whole grid is centred at
/// `(rings, rings)`. Sides are straight chords; renderers may bend arc sides.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PolarTopology {
    /// Number of cells in each ring, centre first. Never empty.
    counts: Vec<usize>,
    /// Id of the first cell of each ring, with the total cell count appended.
    offsets: Vec<usize>,
}

impl PolarTopology {
    /// Creates a grid of `rings` rings, counting the centre cell as ring 0.
    ///
    /// The centre cell always exists, so `0` and `1` both give a grid with just the centre
    /// cell.
    #[must_use]
    pub fn new(rings: usize) -> Self {
        let mut counts = vec![1];
        for ring in 1..rings {
            let previous = counts[ring - 1];
            counts.push(previous * subdivision(ring, previous));
        }

        Self::from_counts(counts)
    }

    /// Creates a grid of `rings` rings, counting the centre cell as ring 0, in which every
    /// ring around the centre has `cells_per_ring` cells. Cells widen outwards, and cell `i`
    /// of every ring covers the same angles. Classical labyrinths use this.
    ///
    /// # Panics
    ///
    /// Panics when `cells_per_ring` is below 3 or above [`MAX_SLOTS`]: it is the side count
    /// of the centre cell.
    #[must_use]
    pub fn uniform(rings: usize, cells_per_ring: usize) -> Self {
        assert!(
            (3..=MAX_SLOTS).contains(&cells_per_ring),
            "cells_per_ring must be 3 to {MAX_SLOTS}, got {cells_per_ring}"
        );

        let counts: Vec<usize> = core::iter::once(1)
            .chain(core::iter::repeat_n(
                cells_per_ring,
                rings.saturating_sub(1),
            ))
            .collect();

        Self::from_counts(counts)
    }

    /// Creates a grid from the cell count of each ring, centre first.
    fn from_counts(counts: Vec<usize>) -> Self {
        let offsets = core::iter::once(0)
            .chain(counts.iter().scan(0, |total, &count| {
                *total += count;
                Some(*total)
            }))
            .collect();

        Self { counts, offsets }
    }

    /// Returns the id of cell `index` of `ring`.
    ///
    /// # Panics
    ///
    /// Panics when the ring or index does not exist.
    #[must_use]
    pub fn cell_at(&self, ring: usize, index: usize) -> CellId {
        assert!(
            index < self.ring_len(ring),
            "ring {ring} has no cell {index}"
        );

        self.offsets[ring] + index
    }

    /// Returns the number of rings, counting the centre cell as ring 0.
    #[must_use]
    pub fn rings(&self) -> usize {
        self.counts.len()
    }

    /// Returns the number of cells in `ring`, or `0` beyond the outermost ring.
    #[must_use]
    pub fn ring_len(&self, ring: usize) -> usize {
        self.counts.get(ring).copied().unwrap_or(0)
    }

    /// Returns the ring of `cell` and its index within the ring; `cell` must be valid.
    #[must_use]
    pub fn position(&self, cell: CellId) -> (usize, usize) {
        let ring = self.offsets.partition_point(|&start| start <= cell) - 1;

        (ring, cell - self.offsets[ring])
    }

    /// Returns the id of cell `index` (wrapping) of `ring`, which must exist.
    fn cell(&self, ring: usize, index: usize) -> CellId {
        self.offsets[ring] + index % self.counts[ring]
    }

    /// Returns how many outward sides each cell of `ring` has: the number of cells of the
    /// next ring outside it, or one boundary side for the outermost ring.
    fn outward_sides(&self, ring: usize) -> usize {
        (self.ring_len(ring + 1) / self.counts[ring]).max(1)
    }

    /// Returns the layout point at `radius` and the angle of `step` out of `steps` around the
    /// circle.
    fn point(&self, radius: usize, step: usize, steps: usize) -> Point2 {
        let centre = index_as_f32(self.rings());
        let angle = TAU * index_as_f32(step) / index_as_f32(steps);
        let radius = index_as_f32(radius);

        Point2::new(
            radius.mul_add(angle.cos(), centre),
            radius.mul_add(angle.sin(), centre),
        )
    }
}

/// Returns by how much ring `ring` subdivides the `previous` cells of the ring inside it,
/// so that its cells are about as wide as they are deep.
fn subdivision(ring: usize, previous: usize) -> usize {
    if ring == 1 {
        return FIRST_RING_CELLS;
    }

    let width = TAU * index_as_f32(ring) / index_as_f32(previous);

    // Width shrinks with every subdivision, so a small ratio always suffices.
    (1_u8..=u8::MAX)
        .find(|&ratio| width / f32::from(ratio) < 1.5)
        .map_or(1, usize::from)
}

impl Topology for PolarTopology {
    fn cell_count(&self) -> usize {
        self.offsets[self.rings()]
    }

    fn slot_count(&self, cell: CellId) -> usize {
        match self.position(cell) {
            (0, _) => self.ring_len(1),
            (ring, _) => self.outward_sides(ring) + 3,
        }
    }

    fn neighbour(&self, cell: CellId, slot: usize) -> Option<CellId> {
        let (ring, index) = self.position(cell);
        if ring == 0 {
            return (slot < self.ring_len(1)).then(|| self.cell(1, slot));
        }

        let outward = self.outward_sides(ring);
        let inward = self.counts[ring] / self.counts[ring - 1];
        let count = self.counts[ring];

        match slot.checked_sub(outward) {
            None if ring + 1 < self.rings() => Some(self.cell(ring + 1, index * outward + slot)),
            None => None,
            Some(0) => Some(self.cell(ring, index + 1)),
            Some(1) => Some(self.cell(ring - 1, index / inward)),
            Some(2) => Some(self.cell(ring, index + count - 1)),
            Some(_) => None,
        }
    }

    fn cell_polygon(&self, cell: CellId) -> Vec<Point2> {
        let (ring, index) = self.position(cell);
        if ring == 0 {
            // A lone centre cell keeps the hexagon of the default first ring.
            let steps = match self.ring_len(1) {
                0 => FIRST_RING_CELLS,
                count => count,
            };
            return (0..steps).map(|step| self.point(1, step, steps)).collect();
        }

        let count = self.counts[ring];
        let outward = self.outward_sides(ring);
        let outer_steps = count * outward;
        let mut polygon: Vec<Point2> = (0..=outward)
            .map(|step| self.point(ring + 1, index * outward + step, outer_steps))
            .collect();
        polygon.push(self.point(ring, index + 1, count));
        polygon.push(self.point(ring, index, count));

        polygon
    }
}
