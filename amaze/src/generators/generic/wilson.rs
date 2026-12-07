//! Wilson's algorithm (loop-erased random walks) on any topology.

use super::neighbours::random_neighbour;
use super::{CellStep, CellVisitor, MazeGenerator, rng_from, seeded_constructors};
use crate::topology::{CellId, PassageGrid, Topology};
use rand::RngExt;
use rand::rngs::StdRng;

/// Wilson's algorithm: from every cell outside the maze, random-walk until the walk hits the
/// maze, erase loops, and add the walk. Samples uniformly among all spanning trees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wilson {
    /// Seed of the random number generator.
    seed: u64,
}

seeded_constructors!(Wilson);

impl MazeGenerator for Wilson {
    fn carve<T: Topology, V: CellVisitor>(&self, grid: &mut PassageGrid<T>, visitor: &mut V) {
        let cell_count = grid.topology().cell_count();
        if cell_count == 0 {
            return;
        }

        let mut rng = rng_from(self.seed);
        let mut in_maze = vec![false; cell_count];
        let mut next = vec![usize::MAX; cell_count];
        let root = rng.random_range(0..cell_count);
        in_maze[root] = true;
        visitor.on_step(CellStep::Visit { cell: root });

        for start in grid.topology().cells() {
            if in_maze[start] {
                continue;
            }

            if !walk_until_maze(grid.topology(), start, &in_maze, &mut next, &mut rng) {
                continue;
            }

            add_walk(grid, start, &mut in_maze, &next, visitor);
        }
    }

    fn name(&self) -> &'static str {
        "wilson"
    }

    fn description(&self) -> &'static str {
        "Wilson's loop-erased random walk algorithm"
    }
}

/// Random-walks from `start` until reaching the maze, recording in `next` the exit taken
/// from each cell last time it was left, which erases loops implicitly.
///
/// Returns `false` when `start` has no neighbours and cannot reach the maze.
fn walk_until_maze<T: Topology>(
    topology: &T,
    start: CellId,
    in_maze: &[bool],
    next: &mut [CellId],
    rng: &mut StdRng,
) -> bool {
    let mut buffer = Vec::new();
    let mut cell = start;

    while !in_maze[cell] {
        let Some(step) = random_neighbour(topology, cell, rng, &mut buffer) else {
            return false;
        };
        next[cell] = step;
        cell = step;
    }

    true
}

/// Adds the loop-erased walk from `start`, following `next`, to the maze.
fn add_walk<T: Topology, V: CellVisitor>(
    grid: &mut PassageGrid<T>,
    start: CellId,
    in_maze: &mut [bool],
    next: &[CellId],
    visitor: &mut V,
) {
    let mut cell = start;

    while !in_maze[cell] {
        let step = next[cell];
        in_maze[cell] = true;
        visitor.on_step(CellStep::Visit { cell });
        grid.open_passage(cell, step);
        visitor.on_step(CellStep::Carve {
            from: cell,
            to: step,
        });
        cell = step;
    }
}
