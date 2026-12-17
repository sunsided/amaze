//! The reverse Aldous-Broder algorithm (last-exit spanning trees) on any topology.

use super::aldous_broder::component_sizes;
use super::forest::{join_leftovers, next_unvisited};
use super::{CellStep, CellVisitor, MazeGenerator, rng_from, seeded_constructors};
use crate::prelude_alloc::*;
use crate::topology::{CellId, PassageGrid, Topology};
use rand::RngExt;
use rand::rngs::StdRng;
use rand::seq::IndexedRandom;

/// Reverse Aldous-Broder: random-walk until every cell is visited, but keep for each cell
/// the passage it was *last* left through, instead of the one it was first entered by.
///
/// Hu, Lyons and Tang prove these last exits, for every cell but the walk's final one, form
/// a uniform spanning tree too (<https://arxiv.org/abs/1907.10196>). On grids with crossing
/// rules, refused tree edges are replaced by random permitted ones, which is no longer
/// exactly uniform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReverseAldousBroder {
    /// Seed of the random number generator.
    seed: u64,
}

seeded_constructors!(ReverseAldousBroder);

impl MazeGenerator for ReverseAldousBroder {
    fn carve<T: Topology, V: CellVisitor>(&self, grid: &mut PassageGrid<T>, visitor: &mut V) {
        let cell_count = grid.topology().cell_count();
        if cell_count == 0 {
            return;
        }

        let mut rng = rng_from(self.seed);
        let sizes = component_sizes(grid.topology());
        let mut walk = LastExitWalk {
            visited: vec![false; cell_count],
            last_exit: vec![None; cell_count],
            slots: Vec::new(),
        };
        let mut scan = 0;
        let mut start = rng.random_range(0..cell_count);

        loop {
            walk.cover_component(grid.topology(), start, sizes[start], &mut rng, visitor);

            match next_unvisited(&walk.visited, &mut scan) {
                Some(next) => start = next,
                None => break,
            }
        }

        for (cell, exit) in walk.last_exit.into_iter().enumerate() {
            let Some((slot, next)) = exit else {
                continue;
            };
            if grid.can_open(cell, slot) {
                grid.set_slot(cell, slot, true);
                visitor.on_step(CellStep::Carve {
                    from: cell,
                    to: next,
                });
            }
        }

        join_leftovers(grid, &mut rng, visitor);
    }

    fn name(&self) -> &'static str {
        "reverse-aldous-broder"
    }

    fn description(&self) -> &'static str {
        "Random walk keeping each cell's last exit; uniform spanning trees"
    }
}

/// A random walk that remembers the last exit of every cell.
struct LastExitWalk {
    /// Whether each cell has been visited.
    visited: Vec<bool>,
    /// For each cell, the slot and neighbour it was last left through; `None` until left,
    /// and for the final cell of its component's walk.
    last_exit: Vec<Option<(usize, CellId)>>,
    /// Scratch space for slot selection.
    slots: Vec<(usize, CellId)>,
}

impl LastExitWalk {
    /// Walks from `start` until all `size` cells of its component are visited, then clears
    /// the last exit of the cell the walk ends on, which becomes the root.
    fn cover_component<T: Topology, V: CellVisitor>(
        &mut self,
        topology: &T,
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
            self.slots.clear();
            self.slots.extend(topology.neighbour_slots(current));
            let Some(&(slot, next)) = self.slots.choose(rng) else {
                break;
            };

            self.last_exit[current] = Some((slot, next));
            current = next;
            if !self.visited[current] {
                self.visited[current] = true;
                remaining -= 1;
                visitor.on_step(CellStep::Visit { cell: current });
            }
        }

        self.last_exit[current] = None;
    }
}
