//! Randomised Kruskal's algorithm on any topology.

use super::{CellStep, CellVisitor, MazeGenerator, rng_from, seeded_constructors};
use crate::generators::helpers::union_find::UnionFind;
use crate::topology::{CellId, PassageGrid, Topology};
use rand::prelude::SliceRandom;

/// Randomised Kruskal: shuffle all inner edges and open each one that joins two separate
/// regions. Produces many short dead ends and a uniform-looking texture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kruskal {
    /// Seed of the random number generator.
    seed: u64,
}

seeded_constructors!(Kruskal);

impl MazeGenerator for Kruskal {
    fn carve<T: Topology, V: CellVisitor>(&self, grid: &mut PassageGrid<T>, visitor: &mut V) {
        let mut rng = rng_from(self.seed);
        let mut edges = inner_edges(grid.topology());
        let mut regions = UnionFind::new(grid.topology().cell_count());
        edges.shuffle(&mut rng);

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
