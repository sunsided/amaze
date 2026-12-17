//! Unicursal labyrinths: a single path without branches.
//!
//! - [`unicursal`] doubles a perfect square maze and walks along both sides of every
//!   passage, which turns the maze into one closed path (Pullen).
//! - [`classical()`] lays out the classical seven-circuit (Cretan) labyrinth on a polar grid.

mod classical;
#[cfg(test)]
mod tests;

pub use classical::classical;

use crate::grid_coord_2d::GridCoord2D;
use crate::topology::{CellId, PassageGrid, SquareTopology, Topology};

/// Turns a perfect maze into a unicursal labyrinth twice as wide and high: every cell
/// becomes a 2×2 block, and the path runs along both sides of every passage and turns at
/// every wall, so it traces the maze's walls once around.
///
/// The result is a single closed loop through every cell (every cell has two open
/// passages); close any one passage to get a path with two ends.
///
/// # Panics
///
/// Panics when `maze` is not perfect, which is the only case where the loop is single.
///
/// # Examples
///
/// ```
/// use amaze::generators::{MazeGenerator, Wilson};
/// use amaze::labyrinth::unicursal;
/// use amaze::topology::{SquareTopology, Topology};
///
/// let maze = Wilson::new(3).generate(SquareTopology::new(6, 4));
/// let labyrinth = unicursal(&maze);
/// assert_eq!(labyrinth.topology().width(), 12);
/// assert!(labyrinth.topology().cells().all(|cell| labyrinth.degree(cell) == 2));
/// ```
#[must_use]
pub fn unicursal(maze: &PassageGrid<SquareTopology>) -> PassageGrid<SquareTopology> {
    assert!(maze.is_perfect(), "only a perfect maze gives a single loop");

    let topology = maze.topology();
    let mut doubled = PassageGrid::new(SquareTopology::new(
        2 * topology.width(),
        2 * topology.height(),
    ));
    for cell in topology.cells() {
        for slot in 0..4 {
            let (inner, outer) = side_quadrants(slot);
            let (a, b) = (
                quadrant(&doubled, topology, cell, inner),
                quadrant(&doubled, topology, cell, outer),
            );
            if maze.is_open(cell, slot) {
                // Both quadrants on this side step across to the neighbour's block.
                doubled.set_slot(a, slot, true);
                doubled.set_slot(b, slot, true);
            } else {
                doubled.open_passage(a, b);
            }
        }
    }

    doubled
}

/// Returns the two quadrants (`(dx, dy)` within a 2×2 block) along side `slot` of a cell.
const fn side_quadrants(slot: usize) -> ((usize, usize), (usize, usize)) {
    match slot {
        SquareTopology::NORTH => ((0, 0), (1, 0)),
        SquareTopology::EAST => ((1, 0), (1, 1)),
        SquareTopology::SOUTH => ((0, 1), (1, 1)),
        _ => ((0, 0), (0, 1)),
    }
}

/// Returns the cell of `doubled` at quadrant `(dx, dy)` of the block of `cell` of `topology`.
fn quadrant(
    doubled: &PassageGrid<SquareTopology>,
    topology: &SquareTopology,
    cell: CellId,
    (dx, dy): (usize, usize),
) -> CellId {
    let coord = topology.coord(cell);
    let at = GridCoord2D::new(2 * coord.x + dx, 2 * coord.y + dy);

    doubled
        .topology()
        .cell_at(at)
        .expect("the doubled grid holds every block")
}
