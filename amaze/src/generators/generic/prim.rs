//! Simplified randomised Prim's algorithm on any topology.

use super::forest::next_unvisited;
use super::{CellStep, CellVisitor, MazeGenerator, rng_from, seeded_constructors};
use crate::topology::{CellId, PassageGrid, Topology};
use rand::RngExt;
use rand::rngs::StdRng;

/// Simplified Prim: grow the maze from a random cell by opening a random frontier edge, one
/// that leads from the maze to a cell outside it. Produces short, branching passages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prim {
    /// Seed of the random number generator.
    seed: u64,
}

seeded_constructors!(Prim);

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
            grow(grid, &mut in_maze, &mut frontier, &mut rng, visitor);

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
    visitor: &mut V,
) {
    while !frontier.is_empty() {
        let (from, slot, to) = frontier.swap_remove(rng.random_range(0..frontier.len()));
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
