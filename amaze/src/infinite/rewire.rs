//! Moves passages of a chunk's spanning tree so that no crossing looks like a swastika.

use crate::collections::HashSet;
use crate::dungeon::pinwheel::{Edge, is_pinwheel, pinwheels};
use crate::dungeon::{DungeonGrid, TileType};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use crate::prelude_alloc::*;

/// Steps from a tile to its neighbours: north, east, south and west.
const DIRECTIONS: [(isize, isize); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// Breaks every pinwheel of `chunk`, whose cells are the tiles with odd coordinates and
/// whose doors lie on the outermost tiles.
///
/// Neighbouring chunks are unknown, so an arm that leaves through a door counts as turning
/// either way: whatever lies behind the door, the crossing is no pinwheel. Each step closes
/// one arm and opens another passage, so the cells stay a spanning tree. Chunks of a single
/// cell have no passage to move and stay as they are.
pub(super) fn break_pinwheels(chunk: &mut DungeonGrid) {
    loop {
        let centres = pinwheels(chunk, Edge::Open);
        let mut changed = false;
        for centre in centres {
            changed |= is_pinwheel(chunk, centre, Edge::Open) && move_an_arm(chunk, centre);
        }

        // Every move leaves fewer pinwheels, so this ends.
        if !changed {
            return;
        }
    }
}

/// Closes an arm of the crossing at `centre` and joins the two halves of the tree elsewhere,
/// so that the chunk has fewer pinwheels. Returns whether that was possible.
fn move_an_arm(chunk: &mut DungeonGrid, centre: GridCoord2D) -> bool {
    let before = pinwheels(chunk, Edge::Open).len();
    for direction in DIRECTIONS {
        let arm = step(centre, direction);
        if !is_inside(chunk, arm) {
            continue;
        }

        chunk.set(arm, TileType::Empty);
        for passage in passages_between_halves(chunk, step(arm, direction)) {
            if passage == arm {
                continue;
            }

            chunk.set(passage, TileType::Floor);
            if pinwheels(chunk, Edge::Open).len() < before {
                return true;
            }

            chunk.set(passage, TileType::Empty);
        }

        chunk.set(arm, TileType::Floor);
    }

    false
}

/// Returns the closed passages between the cells connected to `cell` and all others, those
/// closest to `cell` along the tree first.
fn passages_between_halves(chunk: &DungeonGrid, cell: GridCoord2D) -> Vec<GridCoord2D> {
    let half = chunk.reachable_floors(cell);
    let members: HashSet<GridCoord2D> = half.iter().copied().collect();

    half.iter()
        .filter(|tile| tile.x % 2 == 1 && tile.y % 2 == 1)
        .flat_map(|&cell| DIRECTIONS.map(|direction| (step(cell, direction), direction)))
        .filter(|&(passage, direction)| {
            is_inside(chunk, passage) && !members.contains(&step(passage, direction))
        })
        .map(|(passage, _)| passage)
        .collect()
}

/// Returns whether `passage` joins two cells of the chunk, rather than being a door.
fn is_inside(chunk: &DungeonGrid, passage: GridCoord2D) -> bool {
    passage.x > 0
        && passage.y > 0
        && passage.x + 1 < chunk.width()
        && passage.y + 1 < chunk.height()
}

/// Returns the neighbour of `tile` in `direction`, which must lie on the map.
fn step(tile: GridCoord2D, direction: (isize, isize)) -> GridCoord2D {
    GridCoord2D::new(
        tile.x.wrapping_add_signed(direction.0),
        tile.y.wrapping_add_signed(direction.1),
    )
}
