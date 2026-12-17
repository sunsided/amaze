//! Missions decoded from a vector of genes, for evolutionary search.

use super::mission::{Link, Mission};
use crate::collections::VecDeque;
use crate::prelude_alloc::*;

/// Genes before the per-room ones: the entrance cell and the number of rooms.
const HEAD: usize = 2;

/// Genes per room after the entrance: parent, side, lock and key room.
const PER_ROOM: usize = 4;

/// Share of the lock gene's range that locks a room's door.
const LOCK_CHANCE: f64 = 0.3;

impl Mission {
    /// Returns the number of genes [`Mission::from_genes`] reads for `cols × rows` macro
    /// cells.
    pub(crate) const fn gene_count(cols: usize, rows: usize) -> usize {
        HEAD + PER_ROOM * (cols * rows - 1)
    }

    /// Decodes a mission tree from genes in `0..=1`: the entrance cell, how many rooms to
    /// try, then per room which placed room it hangs off, on which side, whether its door
    /// is locked and which earlier room holds that key. A room whose cell is taken or off
    /// the grid tries the other sides, and is left out when all are blocked.
    ///
    /// Lock `k` guards the `k`-th locked room, and its key lies in a room placed before
    /// it, so every key is reachable with the keys of lower-numbered locks. The goal is the
    /// room farthest from the entrance.
    pub(crate) fn from_genes(cols: usize, rows: usize, genes: &[f64]) -> Self {
        let cells = cols * rows;
        let gene = |i: usize| genes.get(i).copied().unwrap_or(0.0).clamp(0.0, 1.0);
        let pick = |g: f64, n: usize| {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                clippy::cast_precision_loss,
                reason = "small counts"
            )]
            let index = (g * n as f64) as usize;
            index.min(n.saturating_sub(1))
        };

        let start = pick(gene(0), cells);
        let tries = 1 + pick(gene(1), cells);
        let mut placed = vec![start];
        let mut occupied = vec![false; cells];
        occupied[start] = true;
        let (mut links, mut keys) = (Vec::new(), Vec::new());
        for room in 1..tries {
            let base = HEAD + PER_ROOM * (room - 1);
            let from = placed[pick(gene(base), placed.len())];
            let Some(cell) = (0..4)
                .map(|turn| (pick(gene(base + 1), 4) + turn) % 4)
                .find_map(|side| neighbour(cols, rows, from, side).filter(|&c| !occupied[c]))
            else {
                continue;
            };

            let lock = (gene(base + 2) < LOCK_CHANCE).then(|| {
                keys.push(placed[pick(gene(base + 3), placed.len())]);
                keys.len() - 1
            });
            occupied[cell] = true;
            placed.push(cell);
            links.push(Link {
                a: from,
                b: cell,
                lock,
            });
        }

        let goal = farthest(&links, start, cells);

        Self {
            cols,
            rows,
            occupied,
            links,
            start,
            goal,
            keys,
        }
    }
}

/// Returns the macro cell next to `cell` on `side` (0 north, 1 east, 2 south, 3 west).
fn neighbour(cols: usize, rows: usize, cell: usize, side: usize) -> Option<usize> {
    let (x, y) = (cell % cols, cell / cols);
    match side {
        0 => y.checked_sub(1).map(|y| y * cols + x),
        1 => (x + 1 < cols).then(|| cell + 1),
        2 => (y + 1 < rows).then(|| cell + cols),
        _ => x.checked_sub(1).map(|x| y * cols + x),
    }
}

/// Returns the room farthest from `start` along the links, the first one on ties.
fn farthest(links: &[Link], start: usize, cells: usize) -> usize {
    let mut depth = vec![usize::MAX; cells];
    depth[start] = 0;
    let mut queue = VecDeque::from([start]);
    let mut last = start;
    while let Some(at) = queue.pop_front() {
        last = at;
        for link in links {
            let next = match (link.a == at, link.b == at) {
                (true, _) => link.b,
                (_, true) => link.a,
                _ => continue,
            };
            if depth[next] == usize::MAX {
                depth[next] = depth[at] + 1;
                queue.push_back(next);
            }
        }
    }

    last
}
