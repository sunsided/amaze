//! Routes over a coarse grid that never cross or revisit a cell.

use crate::dungeon::drunkard::share;
use crate::prelude_alloc::*;
use rand::RngExt;
use rand::rngs::StdRng;

/// Detours tried per cell of the grid before a route counts as full.
const TRIES_PER_CELL: usize = 30;

/// The size of a coarse grid, whose cells are numbered row by row.
#[derive(Debug, Clone, Copy)]
pub(super) struct Cells {
    /// Cells across, at least 1.
    pub(super) columns: usize,
    /// Cells down, at least 1.
    pub(super) rows: usize,
}

impl Cells {
    /// Returns the column and row of `cell`.
    pub(super) const fn position(self, cell: usize) -> (usize, usize) {
        (cell % self.columns, cell / self.columns)
    }

    /// Returns whether the grid has space for a loop.
    pub(super) const fn fit_loop(self) -> bool {
        self.columns > 1 && self.rows > 1
    }

    /// Returns how many cells there are.
    const fn count(self) -> usize {
        self.columns * self.rows
    }

    /// Returns the cell `steps` columns right and down of `cell`, or `None` off the grid.
    fn offset(self, cell: usize, steps: (isize, isize)) -> Option<usize> {
        let (column, row) = self.position(cell);
        let column = column.checked_add_signed(steps.0)?;
        let row = row.checked_add_signed(steps.1)?;

        (column < self.columns && row < self.rows).then(|| row * self.columns + column)
    }
}

/// Returns a route between opposite ends of the grid's longer side, in order.
pub(super) fn open(cells: Cells, winding: f64, rng: &mut StdRng) -> Vec<usize> {
    let wide = cells.columns >= cells.rows;
    let (length, breadth) = if wide {
        (cells.columns, cells.rows)
    } else {
        (cells.rows, cells.columns)
    };
    let (from, to) = (rng.random_range(0..breadth), rng.random_range(0..breadth));
    let turn = rng.random_range(0..length);

    let before = (0..turn).map(|along| (along, from));
    let crossing = (0..=from.abs_diff(to)).map(|step| {
        let across = if from < to { from + step } else { from - step };
        (turn, across)
    });
    let after = (turn + 1..length).map(|along| (along, to));
    let base = before
        .chain(crossing)
        .chain(after)
        .map(|(along, across)| {
            let (column, row) = if wide {
                (along, across)
            } else {
                (across, along)
            };
            row * cells.columns + column
        })
        .collect();

    Route::new(cells, base, false).wind(winding, rng)
}

/// Returns a route whose last cell is next to its first, in order. The grid must
/// [fit a loop](Cells::fit_loop).
pub(super) fn closed(cells: Cells, winding: f64, rng: &mut StdRng) -> Vec<usize> {
    let mut span = |count: usize| {
        let length = rng.random_range(count.div_ceil(2).max(2)..=count);
        let start = rng.random_range(0..=count - length);
        (start, start + length - 1)
    };
    let (left, right) = span(cells.columns);
    let (top, bottom) = span(cells.rows);

    let base = (left..right)
        .map(|column| (column, top))
        .chain((top..bottom).map(|row| (right, row)))
        .chain((left + 1..=right).rev().map(|column| (column, bottom)))
        .chain((top + 1..=bottom).rev().map(|row| (left, row)))
        .map(|(column, row)| row * cells.columns + column)
        .collect();

    Route::new(cells, base, true).wind(winding, rng)
}

/// A route as a linked list, so detours are spliced in without moving the rest.
#[derive(Debug)]
struct Route {
    /// The grid the route runs over.
    cells: Cells,
    /// The cells on the route: the first one, then in the order they joined it.
    members: Vec<usize>,
    /// The next cell along the route, per cell; `None` at the end and off the route.
    next: Vec<Option<usize>>,
    /// Whether each cell is on the route.
    used: Vec<bool>,
}

impl Route {
    /// Creates a route over `members`, which are neighbours in order, and closes it if
    /// `looped`.
    fn new(cells: Cells, members: Vec<usize>, looped: bool) -> Self {
        let mut next = vec![None; cells.count()];
        let mut used = vec![false; cells.count()];
        for (i, &cell) in members.iter().enumerate() {
            used[cell] = true;
            next[cell] = members
                .get(i + 1)
                .or(members.first().filter(|_| looped))
                .copied();
        }

        Self {
            cells,
            members,
            next,
            used,
        }
    }

    /// Adds random detours until the route covers the share `winding` of the cells it left
    /// free, or too few fit, and returns its cells in order.
    fn wind(mut self, winding: f64, rng: &mut StdRng) -> Vec<usize> {
        let free = self.cells.count() - self.members.len();
        let target = self.members.len() + share(winding, free);
        for _ in 0..TRIES_PER_CELL * self.cells.count() {
            // A detour adds two cells.
            if self.members.len() + 2 > target {
                break;
            }

            self.detour(rng);
        }

        self.in_order()
    }

    /// Replaces a random step of the route by three steps around it, if the two cells on a
    /// random side of it are free.
    fn detour(&mut self, rng: &mut StdRng) {
        let from = self.members[rng.random_range(0..self.members.len())];
        let Some(to) = self.next[from] else {
            return;
        };

        let side = if rng.random() { 1 } else { -1 };
        let sideways = if self.cells.position(from).1 == self.cells.position(to).1 {
            (0, side)
        } else {
            (side, 0)
        };
        let beside = |cell| {
            self.cells
                .offset(cell, sideways)
                .filter(|&cell| !self.used[cell])
        };
        let (Some(out), Some(back)) = (beside(from), beside(to)) else {
            return;
        };

        for (cell, next) in [(from, out), (out, back), (back, to)] {
            self.next[cell] = Some(next);
        }

        for cell in [out, back] {
            self.used[cell] = true;
            self.members.push(cell);
        }
    }

    /// Returns the cells in order, from the first one on.
    fn in_order(&self) -> Vec<usize> {
        core::iter::successors(self.members.first().copied(), |&cell| self.next[cell])
            .take(self.members.len())
            .collect()
    }
}
