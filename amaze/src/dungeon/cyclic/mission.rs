//! The mission graph of a cyclic dungeon, grown by rewrite rules on a grid of macro cells.

use crate::collections::VecDeque;
use crate::prelude_alloc::*;
use rand::RngExt;
use rand::rngs::StdRng;

/// A passage between two neighbouring macro cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Link {
    /// One end, as a macro-cell index (`y * cols + x`).
    pub a: usize,
    /// The other end, a side neighbour of `a`.
    pub b: usize,
    /// The lock on this passage, opened by the key of the same number; `None` when open.
    pub lock: Option<usize>,
}

/// A mission graph: occupied macro cells (rooms), the links between them, start, goal and
/// keys. Every lock's key is reachable with the keys of lower-numbered locks only, so the
/// mission can always be completed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Mission {
    /// Macro cells per row, at least 2.
    pub cols: usize,
    /// Macro rows, at least 2.
    pub rows: usize,
    /// For each macro cell, whether it holds a room.
    pub occupied: Vec<bool>,
    /// The passages; at most one per pair of cells.
    pub links: Vec<Link>,
    /// The cell of the entrance room.
    pub start: usize,
    /// The cell of the goal room.
    pub goal: usize,
    /// For each lock, numbered from 0, the cell whose room holds its key.
    pub keys: Vec<usize>,
}

/// The rewrite rules applied after the first cycle.
#[derive(Debug, Clone, Copy)]
enum Rule {
    /// Replaces a passage by a detour through two new rooms, making its cycle longer.
    Extend,
    /// Adds a detour through two new rooms next to a passage and locks the passage, which
    /// becomes a shortcut once its key is found.
    Shortcut,
    /// Hangs a dead-end room off a room.
    Branch,
}

impl Mission {
    /// Grows a mission on `cols` × `rows` macro cells: a ring of rooms with the entrance on
    /// it, `rewrites` rule applications, a locked goal room as far from the entrance as
    /// possible, and the keys.
    pub fn grow(cols: usize, rows: usize, rewrites: usize, rng: &mut StdRng) -> Self {
        let mut mission = Self::ring(cols, rows, rng);
        for _ in 0..rewrites {
            let rule = [Rule::Extend, Rule::Shortcut, Rule::Branch][rng.random_range(0..3)];
            for _ in 0..8 {
                let applied = match rule {
                    Rule::Extend => mission.detour(rng, false),
                    Rule::Shortcut => mission.detour(rng, true),
                    Rule::Branch => mission.branch(rng),
                };
                if applied {
                    break;
                }
            }
        }

        mission.attach_goal();
        mission.place_keys(rng);
        mission
    }

    /// Returns the first cycle: the border of a random rectangle of 2 to 4 by 2 to 4 macro
    /// cells, with the entrance at its top-left corner.
    fn ring(cols: usize, rows: usize, rng: &mut StdRng) -> Self {
        let (width, height) = (
            rng.random_range(2..=cols.min(4)),
            rng.random_range(2..=rows.min(4)),
        );
        let (x0, y0) = (
            rng.random_range(0..=cols - width),
            rng.random_range(0..=rows - height),
        );
        let mut border: Vec<(usize, usize)> = (x0..x0 + width).map(|x| (x, y0)).collect();
        border.extend((y0 + 1..y0 + height).map(|y| (x0 + width - 1, y)));
        border.extend((x0..x0 + width - 1).rev().map(|x| (x, y0 + height - 1)));
        border.extend((y0 + 1..y0 + height - 1).rev().map(|y| (x0, y)));
        let cells: Vec<usize> = border.iter().map(|&(x, y)| y * cols + x).collect();

        let mut occupied = vec![false; cols * rows];
        for &cell in &cells {
            occupied[cell] = true;
        }

        let links = (0..cells.len())
            .map(|i| Link {
                a: cells[i],
                b: cells[(i + 1) % cells.len()],
                lock: None,
            })
            .collect();

        Self {
            cols,
            rows,
            occupied,
            links,
            start: cells[0],
            goal: cells[0],
            keys: Vec::new(),
        }
    }

    /// Returns the free side neighbour of `cell` in direction `(dx, dy)`, if any.
    fn free(&self, cell: usize, (dx, dy): (isize, isize)) -> Option<usize> {
        let x = (cell % self.cols).checked_add_signed(dx)?;
        let y = (cell / self.cols).checked_add_signed(dy)?;
        let next = y * self.cols + x;

        (x < self.cols && y < self.rows && !self.occupied[next]).then_some(next)
    }

    /// Picks a random open passage and routes a detour around it through the two free cells
    /// beside it; the passage is locked (`keep`) or removed. Returns whether it applied.
    fn detour(&mut self, rng: &mut StdRng, keep: bool) -> bool {
        let index = rng.random_range(0..self.links.len());
        let Link { a, b, lock } = self.links[index];
        let side = if a.abs_diff(b) == 1 { (0, 1) } else { (1, 0) };
        let side = if rng.random_bool(0.5) {
            side
        } else {
            (-side.0, -side.1)
        };
        let (Some(c), Some(d)) = (self.free(a, side), self.free(b, side)) else {
            return false;
        };
        if lock.is_some() {
            return false;
        }

        if keep {
            self.links[index].lock = Some(self.next_lock());
        } else {
            self.links.swap_remove(index);
        }

        self.occupy(c);
        self.occupy(d);
        self.links
            .extend([(a, c), (c, d), (d, b)].map(|(a, b)| Link { a, b, lock: None }));
        true
    }

    /// Hangs a new room off a random room. Returns whether it applied.
    fn branch(&mut self, rng: &mut StdRng) -> bool {
        let rooms: Vec<usize> = (0..self.occupied.len())
            .filter(|&c| self.occupied[c])
            .collect();
        let from = rooms[rng.random_range(0..rooms.len())];
        let side = [(0, -1), (1, 0), (0, 1), (-1, 0)][rng.random_range(0..4)];
        let Some(to) = self.free(from, side) else {
            return false;
        };

        self.occupy(to);
        self.links.push(Link {
            a: from,
            b: to,
            lock: None,
        });
        true
    }

    /// Adds the goal room behind a new lock next to the room farthest from the entrance
    /// that has a free neighbour; without one, the farthest room becomes the goal.
    fn attach_goal(&mut self) {
        let by_distance = self.reachable(usize::MAX);
        for &cell in by_distance.iter().rev() {
            let free = [(0, -1), (1, 0), (0, 1), (-1, 0)]
                .into_iter()
                .find_map(|side| self.free(cell, side));
            if let Some(goal) = free {
                self.occupy(goal);
                let lock = Some(self.next_lock());
                self.links.push(Link {
                    a: cell,
                    b: goal,
                    lock,
                });
                self.goal = goal;
                return;
            }
        }

        self.goal = *by_distance.last().expect("the entrance is reachable");
    }

    /// Places every lock's key in a room reachable with the keys of lower-numbered locks
    /// only, preferring dead ends and never the entrance or the goal when avoidable.
    fn place_keys(&mut self, rng: &mut StdRng) {
        for lock in 0..self.keys.len() {
            let reach = self.reachable(lock);
            let degree = |cell: usize| {
                self.links
                    .iter()
                    .filter(|l| l.a == cell || l.b == cell)
                    .count()
            };
            let rooms: Vec<usize> = reach
                .iter()
                .copied()
                .filter(|&c| c != self.start && c != self.goal)
                .collect();
            let dead_ends: Vec<usize> = rooms.iter().copied().filter(|&c| degree(c) == 1).collect();
            let pool = [dead_ends, rooms, vec![self.start]]
                .into_iter()
                .find(|pool| !pool.is_empty());
            let pool = pool.expect("the entrance is a candidate");
            self.keys[lock] = pool[rng.random_range(0..pool.len())];
        }
    }

    /// Returns the rooms reachable from the entrance through open passages and passages
    /// with a lock below `allowed`, nearest first.
    pub fn reachable(&self, allowed: usize) -> Vec<usize> {
        let mut seen = vec![false; self.occupied.len()];
        seen[self.start] = true;
        let mut queue = VecDeque::from([self.start]);
        let mut order = Vec::new();
        while let Some(cell) = queue.pop_front() {
            order.push(cell);
            for link in &self.links {
                let usable = link.lock.is_none_or(|lock| lock < allowed);
                let next = if link.a == cell {
                    link.b
                } else if link.b == cell {
                    link.a
                } else {
                    continue;
                };
                if usable && !seen[next] {
                    seen[next] = true;
                    queue.push_back(next);
                }
            }
        }

        order
    }

    /// Marks `cell` as holding a room.
    fn occupy(&mut self, cell: usize) {
        self.occupied[cell] = true;
    }

    /// Creates a lock with a key still to place and returns its number.
    fn next_lock(&mut self) -> usize {
        self.keys.push(self.start);
        self.keys.len() - 1
    }
}
