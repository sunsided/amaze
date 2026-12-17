//! Prim's minimum-spanning-tree algorithm over weighted passages, on any topology.

use super::forest::next_unvisited;
use super::weights::EdgeWeights;
use super::{CellStep, CellVisitor, MazeGenerator, rng_from};
use crate::collections::BinaryHeap;
use crate::prelude_alloc::*;
use crate::topology::{CellId, PassageGrid, Topology};
use core::cmp::Ordering;

/// True Prim: weigh every passage, then grow the maze from cell `0` by always opening the
/// lightest passage leading out of it, which builds the minimum spanning tree.
///
/// With [`EdgeWeights::Uniform`] the texture differs from the simplified [`Prim`](super::Prim),
/// which picks frontier edges uniformly; other weights steer the flow of the maze.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TruePrim {
    /// Seed of the random number generator.
    seed: u64,
    /// How passages are weighted.
    weights: EdgeWeights,
}

impl TruePrim {
    /// Creates a generator with random uniform weights that always produces the same maze
    /// for the same seed.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            weights: EdgeWeights::Uniform,
        }
    }

    #[cfg(feature = "std")]
    /// Creates a generator with a random seed.
    #[must_use]
    pub fn new_random() -> Self {
        Self::new(rand::random())
    }

    /// Weighs passages with `weights` instead.
    #[must_use]
    pub const fn with_weights(mut self, weights: EdgeWeights) -> Self {
        self.weights = weights;
        self
    }

    /// Returns the seed.
    #[must_use]
    pub const fn seed(&self) -> u64 {
        self.seed
    }
}

#[cfg(feature = "std")]
impl Default for TruePrim {
    fn default() -> Self {
        Self::new_random()
    }
}

/// A frontier passage `(weight, cell, slot, neighbour)`, ordered lightest first in a max-heap.
#[derive(Debug, Clone, Copy)]
struct Frontier(f32, CellId, usize, CellId);

impl PartialEq for Frontier {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Frontier {}

impl PartialOrd for Frontier {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Frontier {
    fn cmp(&self, other: &Self) -> Ordering {
        // Reversed weights make the max-heap pop the lightest passage; ids break ties
        // deterministically.
        other
            .0
            .total_cmp(&self.0)
            .then_with(|| (other.1, other.2).cmp(&(self.1, self.2)))
    }
}

impl MazeGenerator for TruePrim {
    fn carve<T: Topology, V: CellVisitor>(&self, grid: &mut PassageGrid<T>, visitor: &mut V) {
        let cell_count = grid.topology().cell_count();
        let mut rng = rng_from(self.seed);
        let mut slot_weights: Vec<Vec<f32>> = grid
            .topology()
            .cells()
            .map(|cell| vec![0.0; grid.topology().slot_count(cell)])
            .collect();
        for (cell, slot, neighbour, weight) in
            self.weights.weigh(grid.topology(), &mut rng, self.seed)
        {
            slot_weights[cell][slot] = weight;
            let back = grid
                .topology()
                .opposite_slot(cell, slot)
                .expect("linked cells");
            slot_weights[neighbour][back] = weight;
        }

        let mut in_maze = vec![false; cell_count];
        let mut heap = BinaryHeap::new();
        let mut scan = 0;
        while let Some(start) = next_unvisited(&in_maze, &mut scan) {
            enter(grid, start, &mut in_maze, &slot_weights, &mut heap, visitor);
            while let Some(Frontier(_, cell, slot, neighbour)) = heap.pop() {
                if in_maze[neighbour] || !grid.can_open(cell, slot) {
                    continue;
                }

                grid.set_slot(cell, slot, true);
                visitor.on_step(CellStep::Carve {
                    from: cell,
                    to: neighbour,
                });
                enter(
                    grid,
                    neighbour,
                    &mut in_maze,
                    &slot_weights,
                    &mut heap,
                    visitor,
                );
            }
        }
    }

    fn name(&self) -> &'static str {
        "true-prim"
    }

    fn description(&self) -> &'static str {
        "Prim's minimum spanning tree over weighted passages"
    }
}

/// Adds `cell` to the maze and its passages to cells outside it to the frontier.
fn enter<T: Topology, V: CellVisitor>(
    grid: &PassageGrid<T>,
    cell: CellId,
    in_maze: &mut [bool],
    slot_weights: &[Vec<f32>],
    heap: &mut BinaryHeap<Frontier>,
    visitor: &mut V,
) {
    in_maze[cell] = true;
    visitor.on_step(CellStep::Visit { cell });
    for (slot, neighbour) in grid.topology().neighbour_slots(cell) {
        if !in_maze[neighbour] {
            heap.push(Frontier(slot_weights[cell][slot], cell, slot, neighbour));
            visitor.on_step(CellStep::AddToFrontier { cell: neighbour });
        }
    }
}
