//! Support for topologies with several connected components, where generators carve one
//! tree per component.

use crate::topology::CellId;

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
