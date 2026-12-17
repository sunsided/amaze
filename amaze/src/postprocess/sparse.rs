//! Sparseness: filling dead ends.

use super::dead_ends;
use crate::prelude_alloc::*;
use crate::topology::{CellId, PassageGrid, Topology};
use rand::SeedableRng;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;

/// Fills dead ends, closing their only passage so they become solid, until at least
/// `solid_share` (`0..=1`) of the cells are solid or no dead end can be filled. Returns the
/// number of cells that became solid.
///
/// Passages the topology keeps open (the corridor over a weave tunnel) are not closed.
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
    let initially_solid = solid;

    let mut cells = dead_ends(grid);
    let mut progress = true;
    while progress && !reached(solid, cell_count, solid_share) {
        progress = false;
        cells.shuffle(&mut rng);
        // Only this round's dead ends and the cells they led to can be dead ends next round.
        let mut next_round = Vec::with_capacity(cells.len());
        for cell in cells {
            if reached(solid, cell_count, solid_share) {
                break;
            }

            if let Some(next) = fill_dead_end(grid, cell) {
                progress = true;
                solid += 1 + usize::from(grid.degree(next) == 0);
                next_round.push(next);
            } else {
                next_round.push(cell);
            }
        }

        next_round.sort_unstable();
        next_round.dedup();
        next_round.retain(|&cell| grid.degree(cell) == 1);
        cells = next_round;
    }

    solid - initially_solid
}

/// Closes the only passage of the dead end `cell`, if it still is one and the topology lets
/// the passage close; returns the neighbour it led to.
fn fill_dead_end<T: Topology>(grid: &mut PassageGrid<T>, cell: CellId) -> Option<CellId> {
    if grid.degree(cell) != 1 {
        return None;
    }

    let slot = (0..grid.topology().slot_count(cell)).find(|&slot| grid.is_open(cell, slot))?;
    if !grid.can_close(cell, slot) {
        return None;
    }

    let next = grid.topology().neighbour(cell, slot)?;
    grid.set_slot(cell, slot, false);

    Some(next)
}

/// Returns whether `solid` out of `cell_count` cells reach the share `target`.
fn reached(solid: usize, cell_count: usize, target: f64) -> bool {
    #[expect(clippy::cast_precision_loss, reason = "cell counts are far below 2^52")]
    let share = solid as f64 / cell_count.max(1) as f64;

    share >= target
}
