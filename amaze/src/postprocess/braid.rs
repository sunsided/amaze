//! Braiding: opening dead ends into loops.

use super::dead_ends;
use crate::prelude_alloc::*;
use crate::topology::{PassageGrid, Topology};
use rand::rngs::StdRng;
use rand::seq::{IndexedRandom, SliceRandom};
use rand::{RngExt, SeedableRng};

/// How many dead ends a [`braid`] pass found and left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BraidReport {
    /// Dead ends before the pass.
    pub before: usize,
    /// Dead ends after the pass.
    pub after: usize,
}

/// Opens each dead end, with probability `probability` (`0..=1`), into a neighbour,
/// preferring neighbours that are dead ends too, which removes two at once. Turns a perfect
/// maze into a braid maze with loops; `1.0` removes every dead end the topology allows.
///
/// Cells without any open passage (filled by [`sparsify`](super::sparsify)) are never
/// joined.
///
/// # Examples
///
/// ```
/// use amaze::generators::{MazeGenerator, RecursiveBacktracker};
/// use amaze::postprocess::braid;
/// use amaze::topology::SquareTopology;
///
/// let mut maze = RecursiveBacktracker::new(1).generate(SquareTopology::new(12, 12));
/// let report = braid(&mut maze, 1.0, 7);
/// assert_eq!(report.after, 0);
/// ```
pub fn braid<T: Topology>(grid: &mut PassageGrid<T>, probability: f64, seed: u64) -> BraidReport {
    let mut rng = StdRng::seed_from_u64(seed);
    let probability = probability.clamp(0.0, 1.0);
    let mut cells = dead_ends(grid);
    let before = cells.len();
    cells.shuffle(&mut rng);

    let mut slots = Vec::new();
    for cell in cells {
        if grid.degree(cell) != 1 || !rng.random_bool(probability) {
            continue;
        }

        slots.clear();
        slots.extend(
            grid.topology()
                .neighbour_slots(cell)
                .filter(|&(slot, next)| {
                    !grid.is_open(cell, slot) && grid.degree(next) > 0 && grid.can_open(cell, slot)
                }),
        );
        let dead_end_slots: Vec<_> = slots
            .iter()
            .copied()
            .filter(|&(_, next)| grid.degree(next) == 1)
            .collect();
        let pool = if dead_end_slots.is_empty() {
            &slots
        } else {
            &dead_end_slots
        };
        if let Some(&(slot, _)) = pool.choose(&mut rng) {
            grid.set_slot(cell, slot, true);
        }
    }

    BraidReport {
        before,
        after: dead_ends(grid).len(),
    }
}
