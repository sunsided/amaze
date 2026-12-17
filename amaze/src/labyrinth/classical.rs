//! The classical seven-circuit (Cretan) labyrinth on a polar grid.

use crate::prelude_alloc::*;
use crate::topology::{CellId, PassageGrid, PolarTopology};

/// The order in which the path visits the circuits, numbered from the outside in; the
/// centre comes last.
const CIRCUIT_ORDER: [usize; 7] = [3, 2, 1, 4, 7, 6, 5];

/// The centre, as the circuit after the innermost one.
const CENTRE: usize = 8;

/// The side of the axis a turn happens on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    /// Counter-clockwise of the axis: the highest cell indices of each ring.
    Left,
    /// Clockwise of the axis: the lowest cell indices of each ring.
    Right,
}

impl Side {
    /// Returns the other side.
    const fn other(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

/// A move of the path from circuit `from` to circuit `to` near the axis.
#[derive(Debug, Clone, Copy)]
struct Turn {
    /// The circuit the path leaves; `0` for the entrance from outside.
    from: usize,
    /// The circuit the path enters; [`CENTRE`] for the centre.
    to: usize,
    /// The side of the axis the turn is on.
    side: Side,
    /// Cells away from the axis: `0` when the turn crosses other circuits (it runs right
    /// along the axis), `1` between neighbouring circuits (nested inside the crossing).
    column: usize,
}

/// Lays out the classical seven-circuit labyrinth on a polar grid of seven rings around a
/// centre cell, each ring `cells_per_ring` cells long.
///
/// The path enters the outermost ring at the axis (angle 0, counter-clockwise side), visits
/// the circuits in the order 3, 2, 1, 4, 7, 6, 5 (counted from the outside) with every turn
/// next to the axis, and ends in the centre. It passes every cell exactly once.
///
/// # Panics
///
/// Panics when `cells_per_ring` is below 4 (two turn columns per side) or above
/// [`MAX_SLOTS`](crate::topology::MAX_SLOTS) (the centre cell's sides).
///
/// # Examples
///
/// ```
/// use amaze::labyrinth::classical;
///
/// let labyrinth = classical(16);
/// assert!(labyrinth.is_perfect());
/// assert_eq!(labyrinth.topology().rings(), 8);
/// ```
#[must_use]
pub fn classical(cells_per_ring: usize) -> PassageGrid<PolarTopology> {
    assert!(
        cells_per_ring >= 4,
        "each ring needs two turn columns per side"
    );

    let topology = PolarTopology::uniform(CENTRE, cells_per_ring);
    let path = classical_path(&topology, cells_per_ring);
    let mut grid = PassageGrid::new(topology);
    for pair in path.windows(2) {
        grid.open_passage(pair[0], pair[1]);
    }

    grid
}

/// Returns the cells of the classical path in order, from the entrance to the centre.
fn classical_path(topology: &PolarTopology, n: usize) -> Vec<CellId> {
    let turns = turns();
    let cell = |circuit: usize, side: Side, column: usize| {
        let ring = CENTRE - circuit;
        let index = match side {
            Side::Left => n - 1 - column,
            Side::Right => column,
        };

        topology.cell_at(ring, if ring == 0 { 0 } else { index })
    };

    let mut path = Vec::with_capacity(topology_size(n));
    for (step, turn) in turns.iter().enumerate() {
        let crossed: Vec<usize> = if turn.from < turn.to {
            (turn.from + 1..turn.to).collect()
        } else {
            (turn.to + 1..turn.from).rev().collect()
        };
        path.extend(crossed.into_iter().map(|c| cell(c, turn.side, turn.column)));

        if turn.to == CENTRE {
            path.push(cell(CENTRE, turn.side, 0));
            break;
        }

        // Lap the circuit the long way round to the next turn, on the other side.
        let exit = turns[step + 1];
        let (first, last) = (
            cell(turn.to, turn.side, turn.column),
            cell(turn.to, exit.side, exit.column),
        );
        path.extend(lap(first, last, turn.side, topology));
    }

    path
}

/// Returns the turns of the classical path: the entrance on the left, then alternating sides.
fn turns() -> Vec<Turn> {
    let mut turns = Vec::new();
    let mut from: usize = 0;
    let mut side = Side::Left;
    for to in CIRCUIT_ORDER.into_iter().chain([CENTRE]) {
        let column = usize::from(from.abs_diff(to) == 1 && from != 0);
        turns.push(Turn {
            from,
            to,
            side,
            column,
        });
        from = to;
        side = side.other();
    }

    turns
}

/// Returns the cells of one ring from `first` to `last` inclusive, leaving the axis on
/// `side` and going the long way round.
fn lap(first: CellId, last: CellId, side: Side, topology: &PolarTopology) -> Vec<CellId> {
    let (ring, start) = topology.position(first);
    let (_, end) = topology.position(last);
    let indices: Vec<usize> = match side {
        Side::Left => (end..=start).rev().collect(),
        Side::Right => (start..=end).collect(),
    };

    indices
        .into_iter()
        .map(|index| topology.cell_at(ring, index))
        .collect()
}

/// Returns the cell count of the classical grid with `n` cells per ring.
const fn topology_size(n: usize) -> usize {
    1 + (CENTRE - 1) * n
}
