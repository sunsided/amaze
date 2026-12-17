//! Connected components of a topology's neighbour graph.

use super::{CellId, Topology};
use crate::prelude_alloc::*;

/// Labels every cell of `topology` with the connected component it belongs to.
///
/// Returns the label of each cell and the number of components. Labels run from `0` in the
/// order of each component's lowest cell id. Two cells share a label exactly when a chain of
/// neighbours joins them (crossing rules are ignored, since they never disconnect a grid).
#[must_use]
pub fn component_labels<T: Topology + ?Sized>(topology: &T) -> (Vec<usize>, usize) {
    let mut labels = vec![usize::MAX; topology.cell_count()];
    let mut count = 0;
    let mut stack: Vec<CellId> = Vec::new();

    for start in topology.cells() {
        if labels[start] != usize::MAX {
            continue;
        }

        labels[start] = count;
        stack.push(start);
        while let Some(cell) = stack.pop() {
            for neighbour in topology.neighbours(cell) {
                if labels[neighbour] == usize::MAX {
                    labels[neighbour] = count;
                    stack.push(neighbour);
                }
            }
        }

        count += 1;
    }

    (labels, count)
}
