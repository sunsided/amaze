//! Simplified randomised Prim's algorithm on any topology.

use super::forest::next_unvisited;
use super::{CellStep, CellVisitor, MazeGenerator, SlotWeights, rng_from, seeded_constructors};
use crate::prelude_alloc::*;
use crate::topology::{CellId, PassageGrid, Topology};
use rand::RngExt;
use rand::rngs::StdRng;

/// Simplified Prim: grow the maze from a random cell by opening a random frontier edge, one
/// that leads from the maze to a cell outside it. Produces short, branching passages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prim {
    /// Seed of the random number generator.
    seed: u64,
    /// How strongly each passage direction is preferred.
    weights: SlotWeights,
}

seeded_constructors!(Prim, weighted);

impl MazeGenerator for Prim {
    fn carve<T: Topology, V: CellVisitor>(&self, grid: &mut PassageGrid<T>, visitor: &mut V) {
        let cell_count = grid.topology().cell_count();
        if cell_count == 0 {
            return;
        }

        let mut rng = rng_from(self.seed);
        let mut in_maze = vec![false; cell_count];
        let mut frontier = Vec::new();
        let mut scan = 0;
        let mut start = rng.random_range(0..cell_count);

        loop {
            in_maze[start] = true;
            visitor.on_step(CellStep::Visit { cell: start });
            push_frontier_edges(grid.topology(), start, &in_maze, &mut frontier, visitor);
            grow(
                grid,
                &mut in_maze,
                &mut frontier,
                &mut rng,
                self.weights,
                visitor,
            );

            match next_unvisited(&in_maze, &mut scan) {
                Some(next) => start = next,
                None => break,
            }
        }
    }

    fn name(&self) -> &'static str {
        "prim"
    }

    fn description(&self) -> &'static str {
        "Randomized Prim's algorithm growing from a random frontier"
    }
}

/// Opens random frontier edges until the frontier is empty, which completes the tree of the
/// current component.
fn grow<T: Topology, V: CellVisitor>(
    grid: &mut PassageGrid<T>,
    in_maze: &mut [bool],
    frontier: &mut Vec<(CellId, usize, CellId)>,
    rng: &mut StdRng,
    weights: SlotWeights,
    visitor: &mut V,
) {
    while !frontier.is_empty() {
        let index = pick_edge(grid.topology(), frontier, rng, weights);
        let (from, slot, to) = frontier.swap_remove(index);
        if in_maze[to] || !grid.can_open(from, slot) {
            continue;
        }

        in_maze[to] = true;
        grid.set_slot(from, slot, true);
        visitor.on_step(CellStep::Visit { cell: to });
        visitor.on_step(CellStep::Carve { from, to });
        push_frontier_edges(grid.topology(), to, in_maze, frontier, visitor);
    }
}

/// Adds the edges from `cell` to each of its neighbours outside the maze to `frontier`, as
/// `(cell, slot, neighbour)`.
fn push_frontier_edges<T: Topology, V: CellVisitor>(
    topology: &T,
    cell: CellId,
    in_maze: &[bool],
    frontier: &mut Vec<(CellId, usize, CellId)>,
    visitor: &mut V,
) {
    for (slot, neighbour) in topology.neighbour_slots(cell) {
        if in_maze[neighbour] {
            continue;
        }

        frontier.push((cell, slot, neighbour));
        visitor.on_step(CellStep::AddToFrontier { cell: neighbour });
    }
}

/// Returns the index of a random frontier edge, each with its weight; uniformly when the
/// weights are equal or all 0.
///
/// Each pick scans the frontier once, which is fast enough for interactive sizes; a
/// Fenwick tree would help if weighted Prim gets slow on very large grids.
fn pick_edge<T: Topology>(
    topology: &T,
    frontier: &[(CellId, usize, CellId)],
    rng: &mut StdRng,
    weights: SlotWeights,
) -> usize {
    let weight =
        |&(from, _, to): &(CellId, usize, CellId)| u64::from(weights.weight(topology, from, to));
    let total: u64 = if weights.is_uniform() {
        0
    } else {
        frontier.iter().map(weight).sum()
    };
    if total == 0 {
        return rng.random_range(0..frontier.len());
    }

    let mut pick = rng.random_range(0..total);
    frontier
        .iter()
        .position(|edge| {
            let w = weight(edge);
            if pick < w {
                return true;
            }

            pick -= w;
            false
        })
        .expect("the pick lies below the total")
}
