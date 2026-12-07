//! Random neighbour selection shared by the generic generators.

use crate::topology::{CellId, Topology};
use rand::Rng;
use rand::prelude::IndexedRandom;

/// Picks a uniformly random neighbour of `cell` that satisfies `accept`.
///
/// `buffer` is scratch space reused across calls to avoid allocating per step; its previous
/// contents are discarded.
pub(super) fn random_neighbour_where<T, R>(
    topology: &T,
    cell: CellId,
    rng: &mut R,
    buffer: &mut Vec<CellId>,
    accept: impl Fn(CellId) -> bool,
) -> Option<CellId>
where
    T: Topology,
    R: Rng,
{
    buffer.clear();
    buffer.extend(topology.neighbours(cell).filter(|&n| accept(n)));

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
    random_neighbour_where(topology, cell, rng, buffer, |_| true)
}
