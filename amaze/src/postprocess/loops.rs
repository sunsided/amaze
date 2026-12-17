//! Loop insertion: reopening walls.

use crate::collections::hash_map::Entry;
use crate::collections::{HashMap, VecDeque};
use crate::prelude_alloc::*;
use crate::topology::{CellId, PassageGrid, Topology};
use rand::SeedableRng;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;

/// Which walls [`add_loops`] reopens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopRule {
    /// Any wall between two open cells.
    Random,
    /// Only walls whose two sides are more than `min_detour` steps apart through the maze,
    /// so every loop is a real shortcut (Brogue's rule).
    Shortcut {
        /// Shortest walk between the two sides, in passages, that still counts as close.
        min_detour: usize,
    },
}

/// Opens up to `count` walls between open cells (cells with at least one passage) that the
/// `rule` accepts, in random order, and returns how many it opened.
///
/// # Examples
///
/// ```
/// use amaze::generators::{MazeGenerator, Wilson};
/// use amaze::postprocess::{LoopRule, add_loops};
/// use amaze::topology::SquareTopology;
///
/// let mut maze = Wilson::new(1).generate(SquareTopology::new(10, 10));
/// let opened = add_loops(&mut maze, 5, LoopRule::Shortcut { min_detour: 20 }, 2);
/// assert_eq!(maze.passage_count(), 99 + opened);
/// ```
pub fn add_loops<T: Topology>(
    grid: &mut PassageGrid<T>,
    count: usize,
    rule: LoopRule,
    seed: u64,
) -> usize {
    let mut rng = StdRng::seed_from_u64(seed);
    let mut walls: Vec<(CellId, usize, CellId)> = grid
        .topology()
        .cells()
        .flat_map(|cell| {
            grid.topology()
                .neighbour_slots(cell)
                .map(move |(slot, next)| (cell, slot, next))
        })
        .filter(|&(cell, slot, next)| cell < next && !grid.is_open(cell, slot))
        .collect();
    walls.shuffle(&mut rng);

    let mut opened = 0;
    for (cell, slot, next) in walls {
        if opened == count {
            break;
        }

        // The cheap checks go first: the shortcut search is a breadth-first search.
        let joinable = grid.degree(cell) > 0 && grid.degree(next) > 0 && grid.can_open(cell, slot);
        let accepted = joinable
            && match rule {
                LoopRule::Random => true,
                LoopRule::Shortcut { min_detour } => !within(grid, cell, next, min_detour),
            };
        if accepted {
            grid.set_slot(cell, slot, true);
            opened += 1;
        }
    }

    opened
}

/// Returns whether `to` is at most `limit` passages away from `from`, searching no further.
fn within<T: Topology>(grid: &PassageGrid<T>, from: CellId, to: CellId, limit: usize) -> bool {
    // A map instead of a vector keeps each search proportional to the cells it reaches.
    let mut distance = HashMap::from([(from, 0)]);
    let mut queue = VecDeque::from([from]);

    while let Some(cell) = queue.pop_front() {
        if cell == to {
            return true;
        }

        let steps = distance[&cell];
        if steps == limit {
            continue;
        }

        for next in grid.open_neighbours(cell) {
            if let Entry::Vacant(entry) = distance.entry(next) {
                entry.insert(steps + 1);
                queue.push_back(next);
            }
        }
    }

    false
}
