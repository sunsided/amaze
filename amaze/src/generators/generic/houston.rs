//! Houston's hybrid: Aldous-Broder first, Wilson for the rest.

use super::aldous_broder::{Walk, component_sizes};
use super::wilson::grow_from;
use super::{CellVisitor, MazeGenerator, rng_from, seeded_constructors};
use crate::topology::{PassageGrid, Topology};
use rand::RngExt;

/// Share of the starting component Aldous-Broder covers before Wilson takes over.
const WALK_SHARE: usize = 3;

/// Houston's hybrid of Aldous-Broder and Wilson's algorithm.
///
/// Aldous-Broder is fast while most cells are new and slow at the end; Wilson is the
/// opposite, because its first walks must find a tiny maze. This runs Aldous-Broder until a
/// third of the starting component is in the maze, then lets Wilson finish.
///
/// The result is close to uniform but not exactly: Wilson treats the partial maze as one
/// root, while the walk would have left it from the cell it stopped on. A chi-square test
/// over all 192 spanning trees of a 3×3 grid rejects uniformity at 192,000 samples
/// (χ² ≈ 970 for 191 degrees of freedom), where Wilson and Aldous-Broder pass.
///
/// See Jamis Buck, *Mazes for Programmers*, ch. 4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Houston {
    /// Seed of the random number generator.
    seed: u64,
}

seeded_constructors!(Houston);

impl MazeGenerator for Houston {
    fn carve<T: Topology, V: CellVisitor>(&self, grid: &mut PassageGrid<T>, visitor: &mut V) {
        let cell_count = grid.topology().cell_count();
        if cell_count == 0 {
            return;
        }

        let mut rng = rng_from(self.seed);
        let start = rng.random_range(0..cell_count);
        let walk_cells = (component_sizes(grid.topology())[start] / WALK_SHARE).max(1);
        let mut walk = Walk::new(cell_count);
        walk.cover_component(grid, start, walk_cells, &mut rng, visitor);

        grow_from(grid, walk.into_visited(), &mut rng, visitor);
    }

    fn name(&self) -> &'static str {
        "houston"
    }

    fn description(&self) -> &'static str {
        "Aldous-Broder until a third is carved, then Wilson's algorithm"
    }
}
