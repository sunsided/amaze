//! Support for topologies with several connected components, where generators carve one
//! tree per component.

use super::{CellStep, CellVisitor};
use crate::generators::helpers::union_find::UnionFind;
use crate::prelude_alloc::*;
use crate::topology::{CellId, PassageGrid, Topology};
use rand::rngs::StdRng;
use rand::seq::SliceRandom;

/// Returns the first cell at or after `scan` that is not `visited`, and moves `scan` to it.
///
/// Generators call this after their main loop runs dry to start a tree in the next
/// component. Every cell below `scan` must be visited, which holds because cells are never
/// unvisited again.
pub(super) fn next_unvisited(visited: &[bool], scan: &mut CellId) -> Option<CellId> {
    while *scan < visited.len() && visited[*scan] {
        *scan += 1;
    }

    (*scan < visited.len()).then_some(*scan)
}

/// Joins parts of the maze that are still apart, with random permitted passages that do not
/// close a loop (a Kruskal pass over the closed links).
///
/// Generators whose tree edges a topology may refuse (crossing diagonals, weave tunnels)
/// call this last. It changes nothing when the maze already is one tree per component.
pub(super) fn join_leftovers<T: Topology, V: CellVisitor>(
    grid: &mut PassageGrid<T>,
    rng: &mut StdRng,
    visitor: &mut V,
) {
    let topology = grid.topology();
    let mut joined = UnionFind::new(topology.cell_count());
    let mut closed = Vec::new();
    for cell in topology.cells() {
        for (slot, neighbour) in topology.neighbour_slots(cell) {
            if grid.is_open(cell, slot) {
                joined.union(cell, neighbour);
            } else if cell < neighbour {
                closed.push((cell, slot, neighbour));
            }
        }
    }

    closed.shuffle(rng);
    for (cell, slot, neighbour) in closed {
        if grid.can_open(cell, slot) && joined.union(cell, neighbour) {
            grid.set_slot(cell, slot, true);
            visitor.on_step(CellStep::Carve {
                from: cell,
                to: neighbour,
            });
        }
    }
}
