//! Finds and breaks pinwheels: corridor crossings that look like a swastika by accident.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use super::{DungeonGrid, TileType};
use crate::collections::{HashSet, VecDeque};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};

/// North, east, south and west, clockwise.
const DIRECTIONS: [(isize, isize); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// Longest arm, in tiles from the crossing to its bend, that still reads as part of one shape.
const MAX_ARM: usize = 8;

/// Tiles from the centre to the edge of the small room that replaces a crossing no arm of
/// which can go.
const ROOM_REACH: usize = 2;

/// What an arm does at its end, seen when walking away from the crossing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArmEnd {
    /// The corridor opens to a side.
    Opening {
        /// Whether the tile to the left is floor.
        left: bool,
        /// Whether the tile to the right is floor.
        right: bool,
        /// Whether the tile ahead is floor.
        ahead: bool,
    },
    /// The corridor leaves the map, and what follows is unknown.
    Outside,
}

/// The side an arm turns to, seen when walking away from the crossing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hand {
    /// Anticlockwise arms.
    Left,
    /// Clockwise arms.
    Right,
}

impl ArmEnd {
    /// Returns whether the arm opens to `hand`.
    const fn opens(self, hand: Hand) -> bool {
        match (self, hand) {
            (Self::Opening { left, .. }, Hand::Left) => left,
            (Self::Opening { right, .. }, Hand::Right) => right,
            (Self::Outside, _) => true,
        }
    }

    /// Returns whether the arm opens to one side only, as a plain bend.
    const fn bends(self) -> bool {
        match self {
            Self::Opening { left, right, ahead } => left != right && !ahead,
            Self::Outside => true,
        }
    }
}

/// What a corridor that runs off the edge of a map means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Edge {
    /// It ends there.
    Closed,
    /// It continues in a way that is not known, so it may turn to either side.
    Open,
}

/// Rewrites every pinwheel in `dungeon`, always the same way for the same map.
///
/// A pinwheel is a crossing of one-tile corridors whose four arms all turn the same way
/// within [`MAX_ARM`] tiles. One arm may end in a room or junction instead, which looks the
/// same. The shortest arm that can go without cutting the map apart is filled in, up to the
/// next room or junction; if none can, the crossing becomes a small room. Rooms and junctions
/// that were connected stay connected.
///
/// Call this before placing walls.
pub(crate) fn break_pinwheels(dungeon: &mut DungeonGrid) {
    loop {
        let centres = pinwheels(dungeon, Edge::Closed);
        if centres.is_empty() {
            return;
        }

        for centre in centres {
            // Breaking one pinwheel may have broken this one too.
            if is_pinwheel(dungeon, centre, Edge::Closed) && !fill_an_arm(dungeon, centre) {
                open_room(dungeon, centre);
            }
        }
    }
}

/// Returns the centres of all pinwheels, in a fixed order.
pub(crate) fn pinwheels(dungeon: &DungeonGrid, edge: Edge) -> Vec<GridCoord2D> {
    dungeon
        .floor_iter()
        .filter(|&tile| is_pinwheel(dungeon, tile, edge))
        .collect()
}

/// Returns whether `centre` is a crossing of corridors whose arms all turn the same way, at
/// least three of them as plain bends. With an open `edge` any opening to that side will do,
/// since showing only a part of the map may cut off the others.
pub(crate) fn is_pinwheel(dungeon: &DungeonGrid, centre: GridCoord2D, edge: Edge) -> bool {
    let is_crossing = (0..4).all(|i| {
        let (dx, dy) = DIRECTIONS[i];
        let (sx, sy) = DIRECTIONS[(i + 1) % 4];
        is_floor(dungeon, centre, (dx, dy)) && !is_floor(dungeon, centre, (dx + sx, dy + sy))
    });
    if !is_crossing {
        return false;
    }

    let ends: Vec<ArmEnd> = (0..4)
        .filter_map(|i| arm_end(dungeon, centre, i, edge))
        .collect();

    ends.len() == 4
        && (edge == Edge::Open || ends.iter().filter(|end| end.bends()).count() >= 3)
        && [Hand::Left, Hand::Right]
            .into_iter()
            .any(|hand| ends.iter().all(|end| end.opens(hand)))
}

/// Walks from `centre` in direction `index` of [`DIRECTIONS`] until the corridor opens to a
/// side or leaves the map through an open `edge`. Returns `None` for dead ends and arms
/// longer than [`MAX_ARM`].
fn arm_end(dungeon: &DungeonGrid, centre: GridCoord2D, index: usize, edge: Edge) -> Option<ArmEnd> {
    let mut tile = centre;
    for _ in 0..MAX_ARM {
        let Some(next) = offset(dungeon, tile, DIRECTIONS[index]) else {
            return (edge == Edge::Open).then_some(ArmEnd::Outside);
        };
        if !dungeon.is_floor(next) {
            return None;
        }

        tile = next;
        let left = is_floor(dungeon, tile, DIRECTIONS[(index + 3) % 4]);
        let right = is_floor(dungeon, tile, DIRECTIONS[(index + 1) % 4]);
        if left || right {
            let ahead = is_floor(dungeon, tile, DIRECTIONS[index]);
            return Some(ArmEnd::Opening { left, right, ahead });
        }
    }

    None
}

/// Fills in the shortest corridor leaving `centre` whose loss keeps the rest connected, and
/// returns whether there was one.
fn fill_an_arm(dungeon: &mut DungeonGrid, centre: GridCoord2D) -> bool {
    let mut corridors: Vec<Corridor> = DIRECTIONS
        .iter()
        .filter_map(|&direction| offset(dungeon, centre, direction))
        .map(|first| corridor(dungeon, centre, first))
        .collect();
    corridors.sort_by_key(|corridor| corridor.tiles.len());

    for corridor in corridors {
        set_all(dungeon, &corridor.tiles, TileType::Empty);
        if corridor.end.is_none_or(|end| joined(dungeon, centre, end)) {
            return true;
        }

        set_all(dungeon, &corridor.tiles, TileType::Floor);
    }

    false
}

/// A one-tile corridor without side branches.
#[derive(Debug)]
struct Corridor {
    /// Its tiles, without the crossing it leaves.
    tiles: Vec<GridCoord2D>,
    /// The room or junction tile it leads to; `None` for a dead end.
    end: Option<GridCoord2D>,
}

/// Follows the corridor that leaves `centre` through `first`.
fn corridor(dungeon: &DungeonGrid, centre: GridCoord2D, first: GridCoord2D) -> Corridor {
    let mut tiles = Vec::new();
    let (mut previous, mut tile) = (centre, first);
    while tile != centre {
        let next: Vec<GridCoord2D> = neighbours(dungeon, tile)
            .filter(|&next| next != previous)
            .collect();
        if next.len() > 1 {
            break;
        }

        tiles.push(tile);
        let Some(&next) = next.first() else {
            return Corridor { tiles, end: None };
        };
        (previous, tile) = (tile, next);
    }

    Corridor {
        tiles,
        end: Some(tile),
    }
}

/// Returns whether floor joins `a` and `b`. Searches from both in turn, so the cost is
/// bounded by the smaller side when they are apart.
fn joined(dungeon: &DungeonGrid, a: GridCoord2D, b: GridCoord2D) -> bool {
    if a == b {
        return true;
    }

    let mut seen = [HashSet::from([a]), HashSet::from([b])];
    let mut queues = [VecDeque::from([a]), VecDeque::from([b])];
    for side in [0, 1].into_iter().cycle() {
        let Some(tile) = queues[side].pop_front() else {
            return false;
        };

        for next in neighbours(dungeon, tile) {
            if seen[1 - side].contains(&next) {
                return true;
            }

            if seen[side].insert(next) {
                queues[side].push_back(next);
            }
        }
    }

    false
}

/// Returns the floor tiles next to `tile`, clockwise from the north.
fn neighbours(dungeon: &DungeonGrid, tile: GridCoord2D) -> impl Iterator<Item = GridCoord2D> + '_ {
    DIRECTIONS
        .iter()
        .filter_map(move |&direction| offset(dungeon, tile, direction))
        .filter(|&next| dungeon.is_floor(next))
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
