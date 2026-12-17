//! Recursive backtracking (randomised depth-first search) on any topology.

use super::forest::next_unvisited;
use super::neighbours::weighted_neighbour_where;
use super::{CellStep, CellVisitor, MazeGenerator, SlotWeights, rng_from, seeded_constructors};
use crate::prelude_alloc::*;
use crate::topology::{PassageGrid, Topology};

/// Randomised depth-first search from cell `0`.
///
/// Walks to a random unvisited neighbour while one exists and backtracks along the path
/// otherwise. Produces long, winding corridors with few dead ends (high river factor).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecursiveBacktracker {
    /// Seed of the random number generator.
    seed: u64,
    /// How strongly each passage direction is preferred.
    weights: SlotWeights,
}

seeded_constructors!(RecursiveBacktracker, weighted);

impl MazeGenerator for RecursiveBacktracker {
    fn carve<T: Topology, V: CellVisitor>(&self, grid: &mut PassageGrid<T>, visitor: &mut V) {
        let cell_count = grid.topology().cell_count();
        if cell_count == 0 {
            return;
        }

        let mut rng = rng_from(self.seed);
        let mut visited = vec![false; cell_count];
        let mut buffer = Vec::new();
        let mut path = Vec::new();
        let mut scan = 0;
        let mut current = 0;
        visited[current] = true;
        visitor.on_step(CellStep::Visit { cell: current });

        loop {
            let next = weighted_neighbour_where(
                grid.topology(),
                current,
                &mut rng,
                &mut buffer,
                self.weights,
                |slot, n| !visited[n] && grid.can_open(current, slot),
            );

            if let Some(next) = next {
                path.push(current);
                visitor.on_step(CellStep::AddToFrontier { cell: current });
                grid.open_passage(current, next);
                visitor.on_step(CellStep::Carve {
                    from: current,
                    to: next,
                });
                visited[next] = true;
                visitor.on_step(CellStep::Visit { cell: next });
                current = next;
            } else if let Some(previous) = path.pop() {
                current = previous;
                visitor.on_step(CellStep::Backtrack { to: previous });
            } else if let Some(start) = next_unvisited(&visited, &mut scan) {
                current = start;
                visited[start] = true;
                visitor.on_step(CellStep::Visit { cell: start });
            } else {
                break;
            }
        }
    }

    fn name(&self) -> &'static str {
        "recursive-backtracker"
    }

    fn description(&self) -> &'static str {
        "Depth-first backtracking generator that creates long corridors"
    }
}
