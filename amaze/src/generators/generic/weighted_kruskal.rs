//! Kruskal's minimum-spanning-tree algorithm over weighted passages, on any topology.

use super::weights::EdgeWeights;
use super::{CellStep, CellVisitor, MazeGenerator, rng_from};
use crate::generators::helpers::union_find::UnionFind;
use crate::topology::{PassageGrid, Topology};

/// Weighted Kruskal: weigh every passage and open them lightest first unless they would
/// close a loop. With [`EdgeWeights::Directional`] or [`EdgeWeights::Noise`] the maze flows
/// in a chosen direction or swirls; with uniform weights it matches [`Kruskal`](super::Kruskal)
/// in texture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeightedKruskal {
    /// Seed of the random number generator.
    seed: u64,
    /// How passages are weighted.
    weights: EdgeWeights,
}

impl WeightedKruskal {
    /// Creates a generator with `weights` that always produces the same maze for the same
    /// seed.
    #[must_use]
    pub const fn new(seed: u64, weights: EdgeWeights) -> Self {
        Self { seed, weights }
    }

    #[cfg(feature = "std")]
    /// Creates a generator with a random seed.
    #[must_use]
    pub fn new_random(weights: EdgeWeights) -> Self {
        Self::new(rand::random(), weights)
    }

    /// Returns the seed.
    #[must_use]
    pub const fn seed(&self) -> u64 {
        self.seed
    }
}

impl MazeGenerator for WeightedKruskal {
    fn carve<T: Topology, V: CellVisitor>(&self, grid: &mut PassageGrid<T>, visitor: &mut V) {
        let mut rng = rng_from(self.seed);
        let mut edges = self.weights.weigh(grid.topology(), &mut rng, self.seed);
        edges.sort_by(|a, b| a.3.total_cmp(&b.3));

        let mut regions = UnionFind::new(grid.topology().cell_count());
        for (cell, slot, neighbour, _) in edges {
            if grid.can_open(cell, slot) && regions.union(cell, neighbour) {
                grid.set_slot(cell, slot, true);
                visitor.on_step(CellStep::Carve {
                    from: cell,
                    to: neighbour,
                });
            }
        }
    }

    fn name(&self) -> &'static str {
        "weighted-kruskal"
    }

    fn description(&self) -> &'static str {
        "Kruskal's minimum spanning tree over weighted passages"
    }
}
