//! Random neighbour selection shared by the generic generators.

use super::SlotWeights;
use crate::prelude_alloc::*;
use crate::topology::{CellId, Topology};
use rand::prelude::IndexedRandom;
use rand::{Rng, RngExt};

/// Picks a uniformly random neighbour of `cell` whose `(slot, neighbour)` satisfies `accept`.
///
/// `buffer` is scratch space reused across calls to avoid allocating per step; its previous
/// contents are discarded.
pub(super) fn random_neighbour_where<T, R>(
    topology: &T,
    cell: CellId,
    rng: &mut R,
    buffer: &mut Vec<CellId>,
    accept: impl Fn(usize, CellId) -> bool,
) -> Option<CellId>
where
    T: Topology,
    R: Rng,
{
    buffer.clear();
    buffer.extend(
        topology
            .neighbour_slots(cell)
            .filter(|&(slot, n)| accept(slot, n))
            .map(|(_, n)| n),
    );

    buffer.choose(rng).copied()
}

/// Picks a uniformly random neighbour of `cell`, or `None` for an isolated cell.
pub(super) fn random_neighbour<T, R>(
    topology: &T,
    cell: CellId,
    rng: &mut R,
    buffer: &mut Vec<CellId>,
) -> Option<CellId>
where
    T: Topology,
    R: Rng,
{
    random_neighbour_where(topology, cell, rng, buffer, |_, _| true)
}

/// Picks a random neighbour of `cell` whose `(slot, neighbour)` satisfies `accept`, each
/// with its weight from `weights`. Equal weights draw exactly as
/// [`random_neighbour_where`]; when every candidate weighs 0 they are drawn uniformly.
pub(super) fn weighted_neighbour_where<T, R>(
    topology: &T,
    cell: CellId,
    rng: &mut R,
    buffer: &mut Vec<CellId>,
    weights: SlotWeights,
    accept: impl Fn(usize, CellId) -> bool,
) -> Option<CellId>
where
    T: Topology,
    R: Rng,
{
    let uniform = random_neighbour_where(topology, cell, rng, buffer, accept);
    if weights.is_uniform() || buffer.len() < 2 {
        return uniform;
    }

    let weight = |&n: &CellId| u64::from(weights.weight(topology, cell, n));
    let total: u64 = buffer.iter().map(weight).sum();
    if total == 0 {
        return uniform;
    }

    let mut pick = rng.random_range(0..total);
    buffer.iter().copied().find(|n| {
        let w = weight(n);
        if pick < w {
            return true;
        }

        pick -= w;
        false
    })
}
