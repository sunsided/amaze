//! Chiseled paths: random paths found by removing cells a path does not need.

use crate::prelude_alloc::*;
mod sketch;
#[cfg(test)]
mod tests;

pub use sketch::{SketchError, SketchPath, WINDING};

use crate::collections::VecDeque;
use crate::topology::{CellId, Topology};
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

/// Chiseled paths (Boris the Brave): start with every cell open, then visit the cells in a
/// random order and close each one that start and goal stay connected without. A cell that
/// is needed stays needed, since closing cells only removes routes, so each cell is
/// checked once. What remains is a random path from start to goal that never touches
/// itself: every inner cell has exactly two open neighbours.
///
/// Cells with a higher weight are visited, and so closed, earlier on average, which steers
/// the path away from them.
///
/// # Examples
///
/// ```
/// use amaze::chisel::ChiseledPath;
/// use amaze::topology::{SquareTopology, Topology};
///
/// let grid = SquareTopology::new(20, 12);
/// let open = ChiseledPath::new(&grid, 0, 20 * 12 - 1, 3).carve().unwrap();
/// let cells = open.iter().filter(|&&o| o).count();
/// assert!(cells >= 20 + 12 - 1);
/// ```
#[derive(Debug, Clone)]
pub struct ChiseledPath<'a, T: Topology> {
    /// The cells and their neighbours.
    topology: &'a T,
    /// Where the path starts.
    start: CellId,
    /// Where the path ends.
    goal: CellId,
    /// Seed of the random number generator.
    seed: u64,
    /// Removal weight per cell, all positive; empty for uniform weights.
    weights: Vec<f64>,
    /// Per cell, whether the path may use it; empty for every cell.
    region: Vec<bool>,
}

impl<'a, T: Topology> ChiseledPath<'a, T> {
    /// Creates a chisel for a path from `start` to `goal` with uniform weights.
    #[must_use]
    pub const fn new(topology: &'a T, start: CellId, goal: CellId, seed: u64) -> Self {
        Self {
            topology,
            start,
            goal,
            seed,
            weights: Vec::new(),
            region: Vec::new(),
        }
    }

    /// Sets a removal weight per cell: a cell with twice the weight tends to be closed
    /// first, so the path avoids it. Weights that are not positive and finite count as 1.
    #[must_use]
    pub fn with_weights(mut self, weights: Vec<f64>) -> Self {
        self.weights = weights;
        self
    }

    /// Limits the path to the cells where `region` is `true`; cells past its end are
    /// outside.
    #[must_use]
    pub fn with_region(mut self, region: Vec<bool>) -> Self {
        self.region = region;
        self
    }

    /// Returns which cells stay open, indexed by cell, or `None` when start or goal is no
    /// cell or they are not connected (within the region) to begin with.
    #[must_use]
    pub fn carve(&self) -> Option<Vec<bool>> {
        self.carve_with(|_| {})
    }

    /// Carves like [`Self::carve`] and hands every closed cell to `visit`, in order, for
    /// animation.
    pub fn carve_with(&self, mut visit: impl FnMut(CellId)) -> Option<Vec<bool>> {
        let count = self.topology.cell_count();
        if self.start >= count || self.goal >= count {
            return None;
        }

        let mut open: Vec<bool> = if self.region.is_empty() {
            vec![true; count]
        } else {
            (0..count)
                .map(|cell| self.region.get(cell).copied().unwrap_or(false))
                .collect()
        };
        if !self.connected(&open) {
            return None;
        }

        for cell in self.order() {
            if cell == self.start || cell == self.goal || !open[cell] {
                continue;
            }

            open[cell] = false;
            if self.connected(&open) {
                visit(cell);
            } else {
                open[cell] = true;
            }
        }

        Some(open)
    }

    /// Returns the cells in weighted random order (Efraimidis–Spirakis keys `u^(1/w)`,
    /// largest first).
    fn order(&self) -> Vec<CellId> {
        let mut rng = StdRng::seed_from_u64(self.seed);
        let mut keyed: Vec<(f64, CellId)> = self
            .topology
            .cells()
            .map(|cell| {
                let weight = self
                    .weights
                    .get(cell)
                    .copied()
                    .filter(|w| w.is_finite() && *w > 0.0)
                    .unwrap_or(1.0);
                (
                    rng.random_range(f64::MIN_POSITIVE..1.0)
                        .powf(weight.recip()),
                    cell,
                )
            })
            .collect();
        keyed.sort_by(|a, b| b.0.total_cmp(&a.0));

        keyed.into_iter().map(|(_, cell)| cell).collect()
    }

    /// Returns whether a breadth-first search over open cells reaches the goal from the
    /// start.
    fn connected(&self, open: &[bool]) -> bool {
        if !open[self.start] || !open[self.goal] {
            return false;
        }

        let mut seen = vec![false; open.len()];
        let mut queue = VecDeque::from([self.start]);
        seen[self.start] = true;
        while let Some(cell) = queue.pop_front() {
            if cell == self.goal {
                return true;
            }

            for next in self.topology.neighbours(cell) {
                if open[next] && !seen[next] {
                    seen[next] = true;
                    queue.push_back(next);
                }
            }
        }

        false
    }
}
