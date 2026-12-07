//! Sparseness: filling dead ends.

use super::dead_ends;
use crate::topology::{PassageGrid, Topology};
use rand::SeedableRng;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;

/// Fills dead ends, closing their only passage so they become solid, until at least
/// `solid_share` (`0..=1`) of the cells are solid or no dead end is left. Returns the
/// number of cells filled.
///
/// Each round fills the current dead ends in random order, so corridors shrink evenly from
/// their tips. A perfect maze stays a perfect maze on the cells that remain open.
///
/// # Examples
///
/// ```
/// use amaze::generators::{MazeGenerator, Wilson};
/// use amaze::postprocess::sparsify;
/// use amaze::topology::SquareTopology;
///
/// let mut maze = Wilson::new(1).generate(SquareTopology::new(10, 10));
/// sparsify(&mut maze, 0.5, 3);
/// let solid = (0..100).filter(|&cell| maze.degree(cell) == 0).count();
/// assert!(solid >= 50);
/// ```
pub fn sparsify<T: Topology>(grid: &mut PassageGrid<T>, solid_share: f64, seed: u64) -> usize {
    let mut rng = StdRng::seed_from_u64(seed);
    let cell_count = grid.topology().cell_count();
    let mut solid = grid
        .topology()
        .cells()
        .filter(|&cell| grid.degree(cell) == 0)
        .count();
    let mut filled = 0;

    while !reached(solid, cell_count, solid_share) {
        let mut cells = dead_ends(grid);
        if cells.is_empty() {
            break;
        }

        cells.shuffle(&mut rng);
        for cell in cells {
            if reached(solid, cell_count, solid_share) {
                break;
            }

            let Some(next) = grid.open_neighbours(cell).next() else {
                continue;
            };
            grid.close_passage(cell, next);
            filled += 1;
            solid += 1 + usize::from(grid.degree(next) == 0);
        }
    }

    filled
}

/// Returns whether `solid` out of `cell_count` cells reach the share `target`.
fn reached(solid: usize, cell_count: usize, target: f64) -> bool {
    #[expect(clippy::cast_precision_loss, reason = "cell counts are far below 2^52")]
    let share = solid as f64 / cell_count.max(1) as f64;

    share >= target
}
