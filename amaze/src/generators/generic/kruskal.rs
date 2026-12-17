//! Randomised Kruskal's algorithm on any topology.

use super::{CellStep, CellVisitor, MazeGenerator, SlotWeights, rng_from, seeded_constructors};
use crate::generators::helpers::union_find::UnionFind;
use crate::prelude_alloc::*;
use crate::topology::{CellId, PassageGrid, Topology};
use rand::RngExt;
use rand::prelude::SliceRandom;
use rand::rngs::StdRng;

/// Randomised Kruskal: shuffle all inner edges and open each one that joins two separate
/// regions. Produces many short dead ends and a uniform-looking texture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kruskal {
    /// Seed of the random number generator.
    seed: u64,
    /// How strongly each passage direction is preferred.
    weights: SlotWeights,
}

seeded_constructors!(Kruskal, weighted);

impl MazeGenerator for Kruskal {
    fn carve<T: Topology, V: CellVisitor>(&self, grid: &mut PassageGrid<T>, visitor: &mut V) {
        let mut rng = rng_from(self.seed);
        let mut edges = inner_edges(grid.topology());
        let mut regions = UnionFind::new(grid.topology().cell_count());
        if self.weights.is_uniform() {
            edges.shuffle(&mut rng);
        } else {
            weighted_order(grid.topology(), &mut edges, &mut rng, self.weights);
        }

        for (a, b) in edges {
            if grid.can_open_between(a, b) && regions.union(a, b) {
                grid.open_passage(a, b);
                visitor.on_step(CellStep::Carve { from: a, to: b });
            }
        }
    }

    fn name(&self) -> &'static str {
        "kruskal"
    }

    fn description(&self) -> &'static str {
        "Randomized Kruskal's algorithm using union-find"
    }
}

/// Lists every pair of adjacent cells once, as `(a, b)` with `a < b`, in cell order.
fn inner_edges<T: Topology>(topology: &T) -> Vec<(CellId, CellId)> {
    topology
        .cells()
        .flat_map(|a| topology.neighbours(a).map(move |b| (a, b)))
        .filter(|&(a, b)| a < b)
        .collect()
}

/// Orders `edges` randomly, heavier ones earlier on average (Efraimidis and Spirakis:
/// sort by `u^(1/w)` descending); edges of weight 0 come last, in random order.
fn weighted_order<T: Topology>(
    topology: &T,
    edges: &mut [(CellId, CellId)],
    rng: &mut StdRng,
    weights: SlotWeights,
) {
    let mut keyed: Vec<(f64, (CellId, CellId))> = edges
        .iter()
        .map(|&(a, b)| {
            let u: f64 = rng.random();
            let w = weights.weight(topology, a, b);
            let key = if w == 0 {
                u - 1.0
            } else {
                u.powf(1.0 / f64::from(w))
            };
            (key, (a, b))
        })
        .collect();
    keyed.sort_by(|x, y| y.0.total_cmp(&x.0));
    for (slot, (_, edge)) in edges.iter_mut().zip(keyed) {
        *slot = edge;
    }
}
