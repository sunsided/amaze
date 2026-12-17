//! Tile carving shared by the room-and-corridor dungeons, and floor distances.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use super::{DungeonGenerationStep, DungeonGenerationVisitor, DungeonGrid, TileType};
use crate::collections::{HashSet, VecDeque};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use crate::grid_rect::GridRect;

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
            for next in self.floor_neighbours(coord) {
                if seen.insert(next) {
                    queue.push_back(next);
                }
            }
        }

        order
    }

    /// Returns every tile's step count to the nearest of `sources` over floor, row by row,
    /// or `None` for walls and floor no source reaches: a Dijkstra map with unit steps.
    /// Sources that are not floor are ignored.
    ///
    /// # Examples
    ///
    /// ```
    /// use amaze::dungeon::DrunkardsWalk;
    ///
    /// let dungeon = DrunkardsWalk::new(4).generate(30, 20);
    /// let exit = dungeon.exit().unwrap();
    /// let map = dungeon.floor_distances([exit]);
    /// assert_eq!(map[exit.y * 30 + exit.x], Some(0));
    ///
    /// // The walk digs one connected cave, so every floor tile gets a distance.
    /// let reached = map.iter().filter(|d| d.is_some()).count();
    /// assert_eq!(reached, dungeon.floor_count());
    /// ```
    #[must_use]
    pub fn floor_distances(
        &self,
        sources: impl IntoIterator<Item = GridCoord2D>,
    ) -> Vec<Option<usize>> {
        let width = self.width();
        let mut distances = vec![None; width * self.height()];
        let mut queue = VecDeque::new();
        for source in sources
            .into_iter()
            .filter(|&s| self.get(s) == Some(TileType::Floor))
        {
            distances[source.y * width + source.x] = Some(0);
            queue.push_back(source);
        }

        while let Some(coord) = queue.pop_front() {
            let next_distance = distances[coord.y * width + coord.x].map(|d| d + 1);
            for next in self.floor_neighbours(coord) {
                let index = next.y * width + next.x;
                if distances[index].is_none() {
                    distances[index] = next_distance;
                    queue.push_back(next);
                }
            }
        }

        distances
    }

    /// Returns the two floor tiles farthest apart in the cave or rooms around `start` and
    /// their step count, by two breadth-first sweeps; the best entrance and exit pair. Exact
    /// when the floor has no loops, a lower bound otherwise. `None` when `start` is not
    /// floor.
    #[must_use]
    pub fn floor_diameter(&self, start: GridCoord2D) -> Option<(GridCoord2D, GridCoord2D, usize)> {
        let farthest = |from: GridCoord2D| {
            let distances = self.floor_distances([from]);
            // The first tile row by row wins ties, so the result is deterministic.
            let (index, distance) = distances
                .iter()
                .enumerate()
                .filter_map(|(i, d)| d.map(|d| (i, d)))
                .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)))?;
            Some((
                GridCoord2D::new(index % self.width(), index / self.width()),
                distance,
            ))
        };
        let (first, _) = farthest(start)?;
        let (second, length) = farthest(first)?;

        Some((first, second, length))
    }

    /// Returns the floor tiles beside `coord`, edge neighbours only.
    fn floor_neighbours(&self, coord: GridCoord2D) -> impl Iterator<Item = GridCoord2D> + '_ {
        [
            (coord.x.wrapping_sub(1), coord.y),
            (coord.x + 1, coord.y),
            (coord.x, coord.y.wrapping_sub(1)),
            (coord.x, coord.y + 1),
        ]
        .into_iter()
        .map(|(x, y)| GridCoord2D::new(x, y))
        .filter(|&next| self.get(next) == Some(TileType::Floor))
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
/// floor neighbour, until no corridor stub is left; room floors stay.
pub(super) fn remove_dead_ends(dungeon: &mut DungeonGrid, rooms: &[GridRect]) {
    remove_unreachable(dungeon, rooms);
    let is_stub = |dungeon: &DungeonGrid, coord: GridCoord2D| {
        dungeon.is_floor(coord)
            && !rooms.iter().any(|room| room.contains(coord))
            && dungeon.floor_neighbours(coord).nth(1).is_none()
    };

    // Removing a stub only lowers its neighbours' floor counts, so the order of removal
    // does not change the result and only the neighbours of a removed stub need a recheck.
    let mut stubs: Vec<GridCoord2D> = dungeon
        .floor_iter()
        .filter(|&coord| is_stub(dungeon, coord))
        .collect();
    while let Some(coord) = stubs.pop() {
        if !is_stub(dungeon, coord) {
            continue;
        }

        let neighbours: Vec<GridCoord2D> = dungeon.floor_neighbours(coord).collect();
        dungeon.set(coord, TileType::Empty);
        stubs.extend(neighbours);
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
