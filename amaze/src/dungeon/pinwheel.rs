//! Finds and breaks pinwheels: corridor crossings that look like a swastika by accident.

#[cfg(test)]
mod tests;

use super::{DungeonGrid, TileType};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};

/// North, east, south and west, clockwise.
const DIRECTIONS: [(isize, isize); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// Longest arm, in tiles from the crossing to its bend, that still reads as part of one shape.
const MAX_ARM: usize = 8;

/// Tiles from the centre to the edge of the small room that replaces a crossing no arm of
/// which can go.
const ROOM_REACH: usize = 2;

/// What lies at the end of an arm, seen when walking away from the crossing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ArmEnd {
    /// Whether the tile to the left is floor.
    left: bool,
    /// Whether the tile to the right is floor.
    right: bool,
    /// Whether the tile ahead is floor.
    ahead: bool,
}

/// Rewrites every pinwheel in `dungeon`, always the same way for the same map.
///
/// A pinwheel is a crossing of one-tile corridors whose four arms all turn the same way
/// within [`MAX_ARM`] tiles. One arm may end in a room or junction instead, which looks the
/// same. The shortest arm that can go without cutting the map apart is filled in, up to the
/// next room or junction; if none can, the crossing becomes a small room. Floors that were
/// connected stay connected.
///
/// Call this before placing walls.
pub(super) fn break_pinwheels(dungeon: &mut DungeonGrid) {
    while let Some(centre) = find_pinwheel(dungeon) {
        if !fill_an_arm(dungeon, centre) {
            open_room(dungeon, centre);
        }
    }
}

/// Returns the centre of the first pinwheel, row by row.
fn find_pinwheel(dungeon: &DungeonGrid) -> Option<GridCoord2D> {
    dungeon
        .floor_iter()
        .filter(|&tile| is_pinwheel(dungeon, tile))
        .min_by_key(|tile| (tile.y, tile.x))
}

/// Returns whether `centre` is a crossing of corridors whose arms all turn the same way, at
/// least three of them as plain bends.
fn is_pinwheel(dungeon: &DungeonGrid, centre: GridCoord2D) -> bool {
    let is_crossing = (0..4).all(|i| {
        let (dx, dy) = DIRECTIONS[i];
        let (sx, sy) = DIRECTIONS[(i + 1) % 4];
        is_floor(dungeon, centre, (dx, dy)) && !is_floor(dungeon, centre, (dx + sx, dy + sy))
    });
    if !is_crossing {
        return false;
    }

    let ends: Vec<ArmEnd> = (0..4).filter_map(|i| arm_end(dungeon, centre, i)).collect();
    let turns = |open: fn(&ArmEnd) -> bool, closed: fn(&ArmEnd) -> bool| {
        let bends = ends.iter().filter(|&e| !closed(e) && !e.ahead).count();
        ends.len() == 4 && ends.iter().all(open) && bends >= 3
    };

    turns(|e| e.left, |e| e.right) || turns(|e| e.right, |e| e.left)
}

/// Walks from `centre` in direction `index` of [`DIRECTIONS`] until the corridor opens to a
/// side. Returns `None` for dead ends and arms longer than [`MAX_ARM`].
fn arm_end(dungeon: &DungeonGrid, centre: GridCoord2D, index: usize) -> Option<ArmEnd> {
    let mut tile = centre;
    for _ in 0..MAX_ARM {
        tile = offset(dungeon, tile, DIRECTIONS[index])?;
        let end = ArmEnd {
            left: is_floor(dungeon, tile, DIRECTIONS[(index + 3) % 4]),
            right: is_floor(dungeon, tile, DIRECTIONS[(index + 1) % 4]),
            ahead: is_floor(dungeon, tile, DIRECTIONS[index]),
        };
        if end.left || end.right {
            return Some(end);
        }

        if !end.ahead {
            return None;
        }
    }

    None
}

/// Fills in the shortest corridor leaving `centre` whose loss keeps the rest connected, and
/// returns whether there was one.
fn fill_an_arm(dungeon: &mut DungeonGrid, centre: GridCoord2D) -> bool {
    let connected = dungeon.reachable_floors(centre).len();
    let mut corridors: Vec<Vec<GridCoord2D>> = DIRECTIONS
        .iter()
        .filter_map(|&direction| offset(dungeon, centre, direction))
        .map(|first| corridor(dungeon, centre, first))
        .collect();
    corridors.sort_by_key(Vec::len);

    for corridor in corridors {
        set_all(dungeon, &corridor, TileType::Empty);
        if dungeon.reachable_floors(centre).len() + corridor.len() == connected {
            return true;
        }

        set_all(dungeon, &corridor, TileType::Floor);
    }

    false
}

/// Returns the tiles of the corridor that leaves `centre` through `first`, up to but without
/// the next room or junction.
fn corridor(dungeon: &DungeonGrid, centre: GridCoord2D, first: GridCoord2D) -> Vec<GridCoord2D> {
    let mut tiles = Vec::new();
    let (mut previous, mut tile) = (centre, first);
    while tile != centre {
        let neighbours: Vec<GridCoord2D> = DIRECTIONS
            .iter()
            .filter_map(|&direction| offset(dungeon, tile, direction))
            .filter(|&next| dungeon.is_floor(next))
            .collect();
        if neighbours.len() > 2 {
            break;
        }

        tiles.push(tile);
        let Some(&next) = neighbours.iter().find(|&&next| next != previous) else {
            break;
        };
        (previous, tile) = (tile, next);
    }

    tiles
}

/// Digs a small room around `centre`, inside the map's border.
fn open_room(dungeon: &mut DungeonGrid, centre: GridCoord2D) {
    let (right, bottom) = (dungeon.width() - 2, dungeon.height() - 2);
    for y in centre.y.saturating_sub(ROOM_REACH).max(1)..=(centre.y + ROOM_REACH).min(bottom) {
        for x in centre.x.saturating_sub(ROOM_REACH).max(1)..=(centre.x + ROOM_REACH).min(right) {
            dungeon.set(GridCoord2D::new(x, y), TileType::Floor);
        }
    }
}

/// Sets every one of `tiles` to `tile_type`.
fn set_all(dungeon: &mut DungeonGrid, tiles: &[GridCoord2D], tile_type: TileType) {
    for &tile in tiles {
        dungeon.set(tile, tile_type);
    }
}

/// Returns whether the tile at `step` from `tile` is floor.
fn is_floor(dungeon: &DungeonGrid, tile: GridCoord2D, step: (isize, isize)) -> bool {
    offset(dungeon, tile, step).is_some_and(|next| dungeon.is_floor(next))
}

/// Returns `tile` moved by `step`, or `None` off the map.
fn offset(dungeon: &DungeonGrid, tile: GridCoord2D, step: (isize, isize)) -> Option<GridCoord2D> {
    let x = tile.x.checked_add_signed(step.0)?;
    let y = tile.y.checked_add_signed(step.1)?;

    (x < dungeon.width() && y < dungeon.height()).then(|| GridCoord2D::new(x, y))
}
