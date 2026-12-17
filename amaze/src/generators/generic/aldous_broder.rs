//! The Aldous-Broder algorithm on any topology.

use super::forest::next_unvisited;
use super::neighbours::random_neighbour;
use super::{CellStep, CellVisitor, MazeGenerator, rng_from, seeded_constructors};
use crate::prelude_alloc::*;
use crate::topology::{CellId, PassageGrid, Topology, component_labels};
use rand::RngExt;
use rand::rngs::StdRng;

/// Aldous-Broder: random-walk over the whole grid and open the passage whenever the walk
/// enters a cell for the first time. Samples uniformly among all spanning trees, but needs
/// the full cover time of the walk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AldousBroder {
    /// Seed of the random number generator.
    seed: u64,
}

seeded_constructors!(AldousBroder);

impl MazeGenerator for AldousBroder {
    fn carve<T: Topology, V: CellVisitor>(&self, grid: &mut PassageGrid<T>, visitor: &mut V) {
        let cell_count = grid.topology().cell_count();
        if cell_count == 0 {
            return;
        }

        let mut rng = rng_from(self.seed);
        let mut walk = Walk::new(cell_count);
        let sizes = component_sizes(grid.topology());
        let mut scan = 0;
        let mut start = rng.random_range(0..cell_count);

        loop {
            walk.cover_component(grid, start, sizes[start], &mut rng, visitor);

            match next_unvisited(&walk.visited, &mut scan) {
                Some(next) => start = next,
                None => break,
            }
        }
    }

    fn name(&self) -> &'static str {
        "aldous-broder"
    }

    fn description(&self) -> &'static str {
        "Random-walk algorithm producing uniform spanning trees"
    }
}

/// State of a random walk over the grid.
pub(super) struct Walk {
    /// Whether each cell is part of the maze.
    visited: Vec<bool>,
    /// Scratch space for neighbour selection.
    buffer: Vec<CellId>,
}

impl Walk {
    /// Starts a walk over a grid of `cell_count` cells, none of them visited.
    pub(super) fn new(cell_count: usize) -> Self {
        Self {
            visited: vec![false; cell_count],
            buffer: Vec::new(),
        }
    }

    /// Returns which cells the walk has visited.
    pub(super) fn into_visited(self) -> Vec<bool> {
        self.visited
    }

    /// Random-walks from `start` until `size` cells of its component are visited (all of
    /// them when `size` is the component size), opening the passage into every cell on its
    /// first visit.
    pub(super) fn cover_component<T: Topology, V: CellVisitor>(
        &mut self,
        grid: &mut PassageGrid<T>,
        start: CellId,
        size: usize,
        rng: &mut StdRng,
        visitor: &mut V,
    ) {
        let mut current = start;
        let mut remaining = size - 1;
        self.visited[current] = true;
        visitor.on_step(CellStep::Visit { cell: current });

        while remaining > 0 {
            // A component of more than one cell has no cell without neighbours.
            let Some(next) = random_neighbour(grid.topology(), current, rng, &mut self.buffer)
            else {
                break;
            };

            // Entering a new cell through a passage that would cross an open diagonal is
            // not allowed; stay and draw again. Orthogonal passages never cross, so every
            // cell stays reachable and the walk still covers the component.
            if !self.visited[next] && !grid.can_open_between(current, next) {
                continue;
            }

            if !self.visited[next] {
                self.visited[next] = true;
                remaining -= 1;
                grid.open_passage(current, next);
                visitor.on_step(CellStep::Carve {
                    from: current,
                    to: next,
                });
                visitor.on_step(CellStep::Visit { cell: next });
            }

            current = next;
        }
    }
}

/// Returns, for every cell, the number of cells in its connected component.
pub(super) fn component_sizes<T: Topology>(topology: &T) -> Vec<usize> {
    let (labels, count) = component_labels(topology);
    let mut sizes = vec![0; count];
    for &label in &labels {
        sizes[label] += 1;
    }

    labels.iter().map(|&label| sizes[label]).collect()
}
