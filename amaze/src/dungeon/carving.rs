//! Tile carving shared by the room-and-corridor dungeons.

use super::{DungeonGenerationStep, DungeonGenerationVisitor, DungeonGrid, TileType};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use crate::grid_rect::GridRect;
use std::collections::{HashSet, VecDeque};

impl DungeonGrid {
    /// Returns the floor tiles reachable from `start` through edge neighbours, nearest first;
    /// empty when `start` is not floor.
    #[must_use]
    pub fn reachable_floors(&self, start: GridCoord2D) -> Vec<GridCoord2D> {
        if self.get(start) != Some(TileType::Floor) {
            return Vec::new();
        }

        let mut seen = HashSet::from([start]);
        let mut queue = VecDeque::from([start]);
        let mut order = Vec::new();
        while let Some(coord) = queue.pop_front() {
            order.push(coord);
            let neighbours = [
                (coord.x.wrapping_sub(1), coord.y),
                (coord.x + 1, coord.y),
                (coord.x, coord.y.wrapping_sub(1)),
                (coord.x, coord.y + 1),
            ];
            for (x, y) in neighbours {
                let next = GridCoord2D::new(x, y);
                if self.get(next) == Some(TileType::Floor) && seen.insert(next) {
                    queue.push_back(next);
                }
            }
        }

        order
    }
}

/// Returns the centre tile of `rect`.
pub(super) fn centre(rect: GridRect) -> GridCoord2D {
    GridCoord2D::new(
        rect.origin.x + rect.width / 2,
        rect.origin.y + rect.height / 2,
    )
}

/// Returns the two one-tile-wide segments of an L-shaped corridor from `from` to `to`,
/// horizontal first or vertical first.
pub(super) fn l_corridor(
    from: GridCoord2D,
    to: GridCoord2D,
    horizontal_first: bool,
) -> [GridRect; 2] {
    let elbow = if horizontal_first {
        GridCoord2D::new(to.x, from.y)
    } else {
        GridCoord2D::new(from.x, to.y)
    };

    [segment(from, elbow), segment(elbow, to)]
}

/// Returns the straight one-tile-wide rectangle from `a` to `b`, which share a row or column.
fn segment(a: GridCoord2D, b: GridCoord2D) -> GridRect {
    let origin = GridCoord2D::new(a.x.min(b.x), a.y.min(b.y));

    GridRect::new(origin, a.x.abs_diff(b.x) + 1, a.y.abs_diff(b.y) + 1)
}

/// Sets every tile of `rect` to floor.
pub(super) fn fill(dungeon: &mut DungeonGrid, rect: GridRect) {
    for coord in rect.coords() {
        dungeon.set(coord, TileType::Floor);
    }
}

/// Removes corridor floors not connected to any room, then corridor floors with at most one
/// floor neighbour, repeatedly, so no corridor stub is left; room floors stay.
pub(super) fn remove_dead_ends(dungeon: &mut DungeonGrid, rooms: &[GridRect]) {
    remove_unreachable(dungeon, rooms);
    loop {
        let stubs: Vec<GridCoord2D> = dungeon
            .floor_iter()
            .filter(|&coord| !rooms.iter().any(|room| room.contains(coord)))
            .filter(|&coord| {
                dungeon
                    .neighbour_mask4(coord, |t| t == Some(TileType::Floor))
                    .count_ones()
                    <= 1
            })
            .collect();
        if stubs.is_empty() {
            return;
        }

        for coord in stubs {
            dungeon.set(coord, TileType::Empty);
        }
    }
}

/// Places walls, reports them, sets the exit to the floor farthest from the first room and
/// reports completion.
pub(super) fn finish<V: DungeonGenerationVisitor>(
    dungeon: &mut DungeonGrid,
    rooms: &[GridRect],
    visitor: &mut V,
) {
    dungeon.place_walls8();
    for y in 0..dungeon.height() {
        for x in 0..dungeon.width() {
            let coord = GridCoord2D::new(x, y);
            if dungeon.get(coord) == Some(TileType::Wall) {
                visitor.on_step(&DungeonGenerationStep::PlaceWall { coord });
            }
        }
    }

    let farthest = rooms
        .first()
        .and_then(|&room| dungeon.reachable_floors(centre(room)).last().copied());
    if let Some(exit) = farthest {
        dungeon.set_exit(exit);
        visitor.on_step(&DungeonGenerationStep::SetExit { coord: exit });
    }

    visitor.on_step(&DungeonGenerationStep::Complete);
}

/// Removes every floor that no room reaches through edge neighbours.
fn remove_unreachable(dungeon: &mut DungeonGrid, rooms: &[GridRect]) {
    let mut reached = HashSet::new();
    for room in rooms {
        if !reached.contains(&room.origin) {
            reached.extend(dungeon.reachable_floors(room.origin));
        }
    }

    let unreached: Vec<GridCoord2D> = dungeon
        .floor_iter()
        .filter(|coord| !reached.contains(coord))
        .collect();
    for coord in unreached {
        dungeon.set(coord, TileType::Empty);
    }
}
