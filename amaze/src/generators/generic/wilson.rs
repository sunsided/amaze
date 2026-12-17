//! Wilson's algorithm (loop-erased random walks) on any topology.

use super::neighbours::random_neighbour_where;
use super::{CellStep, CellVisitor, MazeGenerator, rng_from, seeded_constructors};
use crate::prelude_alloc::*;
use crate::topology::{CellId, PassageGrid, Topology, component_labels};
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
        let root = rng.random_range(0..cell_count);
        in_maze[root] = true;
        visitor.on_step(CellStep::Visit { cell: root });

        grow_from(grid, in_maze, &mut rng, visitor);
    }

    fn name(&self) -> &'static str {
        "wilson"
    }

    fn description(&self) -> &'static str {
        "Wilson's loop-erased random walk algorithm"
    }
}

/// Adds every cell outside the maze (`in_maze` is `false`) with loop-erased random walks.
///
/// Components without any maze cell are rooted at the first cell seen. Used by [`Wilson`]
/// after picking its root and by the Houston hybrid after its Aldous-Broder phase.
pub(super) fn grow_from<T: Topology, V: CellVisitor>(
    grid: &mut PassageGrid<T>,
    mut in_maze: Vec<bool>,
    rng: &mut StdRng,
    visitor: &mut V,
) {
    let mut next = vec![usize::MAX; in_maze.len()];
    let (labels, components) = component_labels(grid.topology());
    let mut rooted = vec![false; components];
    for cell in grid.topology().cells().filter(|&cell| in_maze[cell]) {
        rooted[labels[cell]] = true;
    }

    // Crossing diagonals can cut a walk short, so sweep until no cell can be added.
    let mut progress = true;
    while progress {
        progress = false;
        for start in grid.topology().cells() {
            if in_maze[start] {
                continue;
            }

            // The first cell seen in a component without maze cells becomes its root.
            if !rooted[labels[start]] {
                rooted[labels[start]] = true;
                in_maze[start] = true;
                visitor.on_step(CellStep::Visit { cell: start });
                progress = true;
                continue;
            }

            if !walk_until_maze(grid, start, &in_maze, &mut next, rng) {
                continue;
            }

            add_walk(grid, start, &mut in_maze, &next, visitor);
            progress = true;
        }
    }
}

/// Random-walks from `start` until reaching the maze, recording in `next` the exit taken
/// from each cell last time it was left, which erases loops implicitly. The walk only uses
/// passages that would not cross an open one.
///
/// Returns `false` when `start` has no usable neighbours and cannot reach the maze.
fn walk_until_maze<T: Topology>(
    grid: &PassageGrid<T>,
    start: CellId,
    in_maze: &[bool],
    next: &mut [CellId],
    rng: &mut StdRng,
) -> bool {
    let mut buffer = Vec::new();
    let mut cell = start;

    while !in_maze[cell] {
        let from = cell;
        let step = random_neighbour_where(grid.topology(), cell, rng, &mut buffer, |slot, _| {
            grid.can_open(from, slot)
        });
        let Some(step) = step else {
            return false;
        };
        next[cell] = step;
        cell = step;
    }

    true
}

/// Adds the loop-erased walk from `start`, following `next`, to the maze.
///
/// The path is added from its maze end backwards, so every added cell stays connected to the
/// maze. When a step would cross a passage this walk opened before, the remaining cells near
/// `start` stay outside the maze and are picked up by a later walk.
fn add_walk<T: Topology, V: CellVisitor>(
    grid: &mut PassageGrid<T>,
    start: CellId,
    in_maze: &mut [bool],
    next: &[CellId],
    visitor: &mut V,
) {
    let mut path = vec![start];
    while !in_maze[path[path.len() - 1]] {
        path.push(next[path[path.len() - 1]]);
    }

    for pair in path.windows(2).rev() {
        let (cell, step) = (pair[0], pair[1]);
        if !grid.can_open_between(cell, step) {
            return;
        }

        in_maze[cell] = true;
        visitor.on_step(CellStep::Visit { cell });
        grid.open_passage(step, cell);
        visitor.on_step(CellStep::Carve {
            from: step,
            to: cell,
        });
    }
}
