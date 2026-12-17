//! Post-processing passes that reshape a generated maze on any topology.
//!
//! - [`braid()`] opens dead ends into loops (braid mazes).
//! - [`sparsify`] fills dead ends until a share of the cells is solid (sparse corridors).
//! - [`add_loops`] reopens walls, at random or only where they make a real shortcut
//!   (Brogue's rule).
//!
//! All passes are seeded and respect the topology's rules for opening passages (crossings,
//! weave tunnels).

use crate::prelude_alloc::*;
mod braid;
mod loops;
mod sparse;
#[cfg(test)]
mod tests;

pub use braid::{BraidReport, braid};
pub use loops::{LoopRule, add_loops};
pub use sparse::sparsify;

use crate::topology::{CellId, PassageGrid, Topology};

/// Returns the cells of `grid` with exactly one open passage.
fn dead_ends<T: Topology>(grid: &PassageGrid<T>) -> Vec<CellId> {
    grid.topology()
        .cells()
        .filter(|&cell| grid.degree(cell) == 1)
        .collect()
}
