//! The hunt-and-kill algorithm on any topology.

use super::forest::next_unvisited;
use super::neighbours::weighted_neighbour_where;
use super::{CellStep, CellVisitor, MazeGenerator, SlotWeights, rng_from, seeded_constructors};
use crate::prelude_alloc::*;
use crate::topology::{CellId, PassageGrid, Topology};
use rand::RngExt;
use rand::rngs::StdRng;

/// Hunt-and-kill: random-walk through unvisited cells; when stuck, scan the cells in id order
/// for an unvisited cell next to the maze, connect it, and walk on from there. Like the
/// recursive backtracker but without a stack, giving long corridors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HuntAndKill {
    /// Seed of the random number generator.
    seed: u64,
    /// How strongly each passage direction is preferred.
    weights: SlotWeights,
}

seeded_constructors!(HuntAndKill, weighted);

/// Mutable state of one hunt-and-kill run.
struct Hunt {
    /// Random number generator of the run.
    rng: StdRng,
    /// Whether each cell is part of the maze.
    visited: Vec<bool>,
    /// Scratch space for neighbour selection.
    buffer: Vec<CellId>,
    /// How strongly each passage direction is preferred.
    weights: SlotWeights,
    /// Every cell below this id is visited; the hunt starts scanning here.
    scan_from: CellId,
}

impl MazeGenerator for HuntAndKill {
    fn carve<T: Topology, V: CellVisitor>(&self, grid: &mut PassageGrid<T>, visitor: &mut V) {
        let cell_count = grid.topology().cell_count();
        if cell_count == 0 {
            return;
        }

        let mut rng = rng_from(self.seed);
        let start = rng.random_range(0..cell_count);
        let mut hunt = Hunt {
            rng,
            visited: vec![false; cell_count],
            buffer: Vec::new(),
            weights: self.weights,
            scan_from: 0,
        };
        hunt.visited[start] = true;
        visitor.on_step(CellStep::Visit { cell: start });

        let mut current = Some(start);
        while let Some(cell) = current {
            current = hunt
                .walk(grid, cell, visitor)
                .or_else(|| hunt.hunt(grid, visitor))
                .or_else(|| hunt.restart(visitor));
        }
    }

    fn name(&self) -> &'static str {
        "hunt-and-kill"
    }

    fn description(&self) -> &'static str {
        "Random walk with a scanning hunt phase for unvisited cells"
    }
}

impl Hunt {
    /// Carves from `cell` to a random unvisited neighbour and returns it, or `None` when the
    /// walk is stuck.
    fn walk<T: Topology, V: CellVisitor>(
        &mut self,
        grid: &mut PassageGrid<T>,
        cell: CellId,
        visitor: &mut V,
    ) -> Option<CellId> {
        let visited = &self.visited;
        let next = weighted_neighbour_where(
            grid.topology(),
            cell,
            &mut self.rng,
            &mut self.buffer,
            self.weights,
            |slot, n| !visited[n] && grid.can_open(cell, slot),
        )?;

        self.connect(grid, cell, next, visitor);
        Some(next)
    }

    /// Finds the first unvisited cell next to the maze, connects it to a random visited
    /// neighbour and returns it, or `None` when every reachable cell is visited.
    fn hunt<T: Topology, V: CellVisitor>(
        &mut self,
        grid: &mut PassageGrid<T>,
        visitor: &mut V,
    ) -> Option<CellId> {
        while self.scan_from < self.visited.len() && self.visited[self.scan_from] {
            self.scan_from += 1;
        }

        for cell in self.scan_from..self.visited.len() {
            if self.visited[cell] {
                continue;
            }

            let visited = &self.visited;
            let anchor = weighted_neighbour_where(
                grid.topology(),
                cell,
                &mut self.rng,
                &mut self.buffer,
                self.weights,
                |slot, n| visited[n] && grid.can_open(cell, slot),
            );

            if let Some(anchor) = anchor {
                visitor.on_step(CellStep::Backtrack { to: anchor });
                self.connect(grid, anchor, cell, visitor);
                return Some(cell);
            }
        }

        None
    }

    /// Starts a new tree at the first unvisited cell, which lies in a component the maze
    /// cannot reach, and returns it; `None` when every cell is visited.
    fn restart<V: CellVisitor>(&mut self, visitor: &mut V) -> Option<CellId> {
        let cell = next_unvisited(&self.visited, &mut self.scan_from)?;
        self.visited[cell] = true;
        visitor.on_step(CellStep::Visit { cell });

        Some(cell)
    }

    /// Opens the passage from the maze cell `from` to the new cell `to`.
    fn connect<T: Topology, V: CellVisitor>(
        &mut self,
        grid: &mut PassageGrid<T>,
        from: CellId,
        to: CellId,
        visitor: &mut V,
    ) {
        self.visited[to] = true;
        grid.open_passage(from, to);
        visitor.on_step(CellStep::Carve { from, to });
        visitor.on_step(CellStep::Visit { cell: to });
    }
}
