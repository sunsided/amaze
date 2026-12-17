//! The growing tree algorithm on any topology.

use super::forest::next_unvisited;
use super::neighbours::weighted_neighbour_where;
use super::{CellStep, CellVisitor, MazeGenerator, SlotWeights, rng_from};
use crate::collections::VecDeque;
use crate::generators::{CellSelector, NewestCell};
use crate::prelude_alloc::*;
use crate::topology::{PassageGrid, Topology};
use rand::RngExt;

/// Growing tree: keep a list of active cells, pick one with a [`CellSelector`], carve to a
/// random unvisited neighbour or retire the cell when it has none.
///
/// The selector sets the texture: [`NewestCell`] behaves like the recursive backtracker,
/// [`crate::generators::RandomCell`] like Prim's algorithm, and
/// [`crate::generators::MixedCell`] blends the two.
#[derive(Debug, Clone, Copy)]
pub struct GrowingTree<S: CellSelector = NewestCell> {
    /// Seed of the random number generator.
    seed: u64,
    /// Chooses which active cell to grow from.
    selector: S,
    /// How strongly each passage direction is preferred.
    weights: SlotWeights,
}

impl<S: CellSelector> GrowingTree<S> {
    /// Creates a deterministic generator with the given seed and selector.
    #[must_use]
    pub const fn new(seed: u64, selector: S) -> Self {
        Self {
            seed,
            selector,
            weights: SlotWeights::UNIFORM,
        }
    }

    /// Sets how strongly each passage direction is preferred.
    #[must_use]
    pub const fn with_slot_weights(mut self, weights: SlotWeights) -> Self {
        self.weights = weights;
        self
    }

    #[cfg(feature = "std")]
    /// Creates a generator with a random seed and the given selector.
    #[must_use]
    pub fn new_random(selector: S) -> Self {
        Self::new(rand::random(), selector)
    }

    /// Returns the seed.
    #[must_use]
    pub const fn seed(&self) -> u64 {
        self.seed
    }

    /// Returns the cell selector.
    #[must_use]
    pub const fn selector(&self) -> &S {
        &self.selector
    }
}

#[cfg(feature = "std")]
impl<S: CellSelector + Default> Default for GrowingTree<S> {
    fn default() -> Self {
        Self::new_random(S::default())
    }
}

impl<S: CellSelector> MazeGenerator for GrowingTree<S> {
    fn carve<T: Topology, V: CellVisitor>(&self, grid: &mut PassageGrid<T>, visitor: &mut V) {
        let cell_count = grid.topology().cell_count();
        if cell_count == 0 {
            return;
        }

        let mut rng = rng_from(self.seed);
        let mut visited = vec![false; cell_count];
        let mut buffer = Vec::new();
        let mut scan = 0;
        let start = rng.random_range(0..cell_count);
        let mut active = VecDeque::from([start]);
        visited[start] = true;
        visitor.on_step(CellStep::Visit { cell: start });
        visitor.on_step(CellStep::AddToFrontier { cell: start });

        loop {
            if active.is_empty() {
                let Some(start) = next_unvisited(&visited, &mut scan) else {
                    break;
                };
                visited[start] = true;
                active.push_back(start);
                visitor.on_step(CellStep::Visit { cell: start });
                visitor.on_step(CellStep::AddToFrontier { cell: start });
            }

            let index = self.selector.select(&mut rng, active.len());
            let cell = active[index];
            let next = weighted_neighbour_where(
                grid.topology(),
                cell,
                &mut rng,
                &mut buffer,
                self.weights,
                |slot, n| !visited[n] && grid.can_open(cell, slot),
            );

            let Some(next) = next else {
                active.remove(index);
                visitor.on_step(CellStep::Backtrack { to: cell });
                continue;
            };

            grid.open_passage(cell, next);
            visited[next] = true;
            active.push_back(next);
            visitor.on_step(CellStep::Carve {
                from: cell,
                to: next,
            });
            visitor.on_step(CellStep::Visit { cell: next });
            visitor.on_step(CellStep::AddToFrontier { cell: next });
        }
    }

    fn name(&self) -> &'static str {
        "growing-tree"
    }

    fn description(&self) -> &'static str {
        "Growing tree with a configurable cell selection strategy"
    }
}
