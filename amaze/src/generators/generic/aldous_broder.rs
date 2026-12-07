//! The Aldous-Broder algorithm on any topology.

use super::neighbours::random_neighbour;
use super::{CellStep, CellVisitor, MazeGenerator, rng_from, seeded_constructors};
use crate::topology::{PassageGrid, Topology};
use rand::RngExt;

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
        let mut visited = vec![false; cell_count];
        let mut buffer = Vec::new();
        let mut current = rng.random_range(0..cell_count);
        let mut remaining = cell_count - 1;
        visited[current] = true;
        visitor.on_step(CellStep::Visit { cell: current });

        while remaining > 0 {
            // Only a cell without neighbours stops the walk; it is the whole (connected) grid.
            let Some(next) = random_neighbour(grid.topology(), current, &mut rng, &mut buffer)
            else {
                break;
            };

            // Entering a new cell through a passage that would cross an open diagonal is
            // not allowed; stay and draw again. Orthogonal passages never cross, so every
            // cell stays reachable and the walk still covers the grid.
            if !visited[next] && !grid.can_open_between(current, next) {
                continue;
            }

            if !visited[next] {
                visited[next] = true;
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

    fn name(&self) -> &'static str {
        "aldous-broder"
    }

    fn description(&self) -> &'static str {
        "Random-walk algorithm producing uniform spanning trees"
    }
}
