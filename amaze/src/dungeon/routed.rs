//! Rooms joined by corridors that are routed all at once, so they keep apart instead of
//! piling up.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use super::pinwheel::break_pinwheels;
use super::tinykeep::delaunay::delaunay_edges;
use super::{DungeonGrid, TileType};
use crate::generators::helpers::union_find::UnionFind;
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D, line4};
use connector_routing::{Connector, DirSet, Point, Port, PortId, Rect, Scene, global, nudge};
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{RngExt, SeedableRng};

/// A room: its outline (walls) runs from `(x0, y0)` to `(x1, y1)`, both included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Room {
    /// Left wall column.
    x0: usize,
    /// Top wall row.
    y0: usize,
    /// Right wall column.
    x1: usize,
    /// Bottom wall row.
    y1: usize,
}

impl Room {
    /// Returns whether the rooms come closer than `gap` tiles.
    const fn crowds(&self, other: &Self, gap: usize) -> bool {
        self.x0 <= other.x1 + gap
            && other.x0 <= self.x1 + gap
            && self.y0 <= other.y1 + gap
            && other.y0 <= self.y1 + gap
    }

    /// Returns the centre in tiles.
    #[expect(clippy::cast_precision_loss, reason = "map sizes are small")]
    fn centre(&self) -> (f64, f64) {
        (
            (self.x0 + self.x1) as f64 / 2.0,
            (self.y0 + self.y1) as f64 / 2.0,
        )
    }

    /// Returns the door candidates on the wall that faces `towards`, every other tile
    /// and away from the corners, each with the direction a corridor leaves in.
    fn doors_facing(&self, towards: (f64, f64)) -> Vec<(GridCoord2D, DirSet)> {
        let (cx, cy) = self.centre();
        let (dx, dy) = (towards.0 - cx, towards.1 - cy);
        let horizontal = (self.x0 + 2..self.x1 - 1).step_by(2);
        let vertical = (self.y0 + 2..self.y1 - 1).step_by(2);

        // `connector-routing` points y up, so leaving through the top row is "down".
        match (dx.abs() > dy.abs(), dx > 0.0, dy > 0.0) {
            (true, true, _) => vertical
                .map(|y| (GridCoord2D::new(self.x1, y), DirSet::RIGHT))
                .collect(),
            (true, false, _) => vertical
                .map(|y| (GridCoord2D::new(self.x0, y), DirSet::LEFT))
                .collect(),
            (false, _, true) => horizontal
                .map(|x| (GridCoord2D::new(x, self.y1), DirSet::UP))
                .collect(),
            (false, _, false) => horizontal
                .map(|x| (GridCoord2D::new(x, self.y0), DirSet::DOWN))
                .collect(),
        }
    }
}

/// Pairs of room indices to join.
type Pairs = Vec<(usize, usize)>;

/// A corridor to route: two doors with the directions their corridors leave in.
type Link = ((GridCoord2D, DirSet), (GridCoord2D, DirSet));

/// Rooms joined by corridors routed with
/// [`connector-routing`](https://sunsided.github.io/planning-and-search/crates/connector-routing/):
/// rooms are scattered with space between them, a minimum spanning tree over their
/// centres plus a share of the remaining Delaunay edges picks which rooms to join, and
/// all corridors are routed at once as orthogonal paths around the rooms, with
/// negotiated congestion (rip-up and reroute) and nudging that keeps corridors at least
/// one wall apart. Corridors bend rarely, avoid each other and never cut through a room;
/// each leaves its room through a door on the wall that faces the room it joins.
///
/// Crossings whose arms all turn the same way look like a swastika, so one arm is filled in
/// or the crossing becomes a small room.
///
/// Needs the `routing` feature.
///
/// # Examples
///
/// ```
/// use amaze::dungeon::RoutedRooms;
///
/// let dungeon = RoutedRooms::new(2).generate(80, 50);
/// assert!(dungeon.floor_count() > 400);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoutedRooms {
    /// Seed of the random number generator.
    seed: u64,
    /// Number of rooms to try to place.
    rooms: usize,
    /// Share of the Delaunay edges beyond the spanning tree that also get a corridor.
    loop_share: f64,
}

impl RoutedRooms {
    /// Creates a generator with up to 12 rooms and 20 % extra corridors for loops that
    /// always builds the same dungeon for the same seed.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            rooms: 12,
            loop_share: 0.2,
        }
    }

    /// Sets the most rooms to place. Fewer fit on small maps: each room keeps four tiles
    /// from the others and the edge, and placement gives up after 30 tries per room.
    #[must_use]
    pub const fn with_rooms(mut self, rooms: usize) -> Self {
        self.rooms = rooms;
        self
    }

    /// Sets the share of extra corridors that close loops; clamped to `0..=1`.
    ///
    /// # Panics
    ///
    /// Panics when `loop_share` is NaN.
    #[must_use]
    pub fn with_loop_share(mut self, loop_share: f64) -> Self {
        assert!(!loop_share.is_nan(), "the loop share must be a number");
        self.loop_share = loop_share.clamp(0.0, 1.0);
        self
    }

    /// Builds a dungeon `width` × `height` tiles large. Maps under 20 tiles on a side stay
    /// empty. When a wall runs out of doors or the router cannot join every pair, it
    /// retries without the loops, and failing that leaves the rooms unconnected.
    #[must_use]
    pub fn generate(&self, width: usize, height: usize) -> DungeonGrid {
        let mut dungeon = DungeonGrid::new(width, height);
        if width < 20 || height < 20 {
            return dungeon;
        }

        let mut rng = StdRng::seed_from_u64(self.seed);
        let rooms = self.place_rooms(width, height, &mut rng);
        for room in &rooms {
            carve_room(&mut dungeon, room);
        }

        let (tree, loops) = self.pick_pairs(&rooms, &mut rng);
        let all: Vec<(usize, usize)> = tree.iter().chain(&loops).copied().collect();
        let routed = [all, tree]
            .into_iter()
            .find_map(|pairs| route(&rooms, &doors(&rooms, &pairs, &mut rng)?, width, height));
        if let Some((links, traces)) = routed {
            for ((a, _), (b, _)) in links {
                dungeon.set(a, TileType::Floor);
                dungeon.set(b, TileType::Floor);
            }

            for trace in &traces {
                carve_trace(&mut dungeon, trace);
            }
        }

        break_pinwheels(&mut dungeon);
        dungeon.place_walls();

        dungeon
    }

    /// Scatters up to `rooms` rooms, each at least four tiles from the others and the map's
    /// edge, so corridors fit between them.
    fn place_rooms(&self, width: usize, height: usize, rng: &mut StdRng) -> Vec<Room> {
        let mut rooms: Vec<Room> = Vec::new();
        for _ in 0..self.rooms.saturating_mul(30) {
            if rooms.len() >= self.rooms {
                break;
            }

            let (w, h) = (rng.random_range(6..=12), rng.random_range(6..=10));
            if width <= w + 10 || height <= h + 10 {
                continue;
            }

            let (x0, y0) = (
                rng.random_range(5..width - w - 5),
                rng.random_range(5..height - h - 5),
            );
            let room = Room {
                x0,
                y0,
                x1: x0 + w,
                y1: y0 + h,
            };
            if rooms.iter().all(|other| !room.crowds(other, 4)) {
                rooms.push(room);
            }
        }

        rooms
    }

    /// Returns the room pairs to join: a minimum spanning tree over the room centres, and
    /// the loops, a share of the Delaunay edges outside it.
    fn pick_pairs(&self, rooms: &[Room], rng: &mut StdRng) -> (Pairs, Pairs) {
        let centres: Vec<(f64, f64)> = rooms.iter().map(Room::centre).collect();
        let length = |&(a, b): &(usize, usize)| {
            (centres[a].0 - centres[b].0).hypot(centres[a].1 - centres[b].1)
        };
        let by_length = |p: &(usize, usize), q: &(usize, usize)| length(p).total_cmp(&length(q));

        // Kruskal over every pair, not only the Delaunay edges, so the tree spans all rooms
        // even when the triangulation of near-collinear centres misses an edge.
        let mut pairs: Pairs = (0..rooms.len())
            .flat_map(|a| (a + 1..rooms.len()).map(move |b| (a, b)))
            .collect();
        pairs.sort_by(by_length);
        let mut sets = UnionFind::new(rooms.len());
        let tree: Pairs = pairs
            .into_iter()
            .filter(|&(a, b)| sets.union(a, b))
            .collect();

        let mut rest: Pairs = delaunay_edges(&centres)
            .into_iter()
            .map(|(a, b)| (a.min(b), a.max(b)))
            .filter(|edge| !tree.contains(edge))
            .collect();
        rest.sort_by(by_length);
        rest.shuffle(rng);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "few edges"
        )]
        let keep = (rest.len() as f64 * self.loop_share).round() as usize;
        rest.truncate(keep);

        (tree, rest)
    }
}

#[cfg(feature = "std")]
impl Default for RoutedRooms {
    fn default() -> Self {
        Self::new(rand::random())
    }
}

/// Picks a door on each room of every pair, on the walls that face each other, never
/// using a door twice; `None` when a wall runs out of doors.
fn doors(rooms: &[Room], pairs: &[(usize, usize)], rng: &mut StdRng) -> Option<Vec<Link>> {
    let mut used = Vec::new();
    let mut pick = |room: usize, other: usize, rng: &mut StdRng| {
        let mut candidates = rooms[room].doors_facing(rooms[other].centre());
        candidates.retain(|(tile, _)| !used.contains(tile));
        let door = *candidates.get(rng.random_range(0..candidates.len().max(1)))?;
        used.push(door.0);
        Some(door)
    };

    pairs
        .iter()
        .map(|&(a, b)| Some((pick(a, b, rng)?, pick(b, a, rng)?)))
        .collect()
}

/// Routes every link around the rooms inside a frame along the map's edge, and returns
/// the links with their nudged corridors as polylines, or `None` when routing fails.
fn route(
    rooms: &[Room],
    links: &[Link],
    width: usize,
    height: usize,
) -> Option<(Vec<Link>, Vec<Vec<Point>>)> {
    let (w, h) = (coordinate(width) - 1, coordinate(height) - 1);
    let frame = [
        Rect::new(-3, -3, w + 3, 0),
        Rect::new(-3, h, w + 3, h + 3),
        Rect::new(-3, 0, 0, h),
        Rect::new(w, 0, w + 3, h),
    ];
    let boxes: Vec<Rect> = rooms
        .iter()
        .map(|r| {
            Rect::new(
                coordinate(r.x0),
                coordinate(r.y0),
                coordinate(r.x1),
                coordinate(r.y1),
            )
        })
        .chain(frame)
        .collect();

    let mut scene = Scene::new();
    for &rect in &boxes {
        scene.add_obstacle(rect).ok()?;
    }

    let mut port = |(tile, directions): (GridCoord2D, DirSet)| -> Option<PortId> {
        scene
            .add_port(Port::new(
                Point::new(coordinate(tile.x), coordinate(tile.y)),
                directions,
            ))
            .ok()
    };
    let connectors: Vec<Connector<PortId>> = links
        .iter()
        .map(|&(a, b)| {
            Some(Connector {
                source: port(a)?,
                target: port(b)?,
            })
        })
        .collect::<Option<_>>()?;

    let config = global::Config {
        separation: 2,
        ..global::Config::default()
    };
    let routing = global::route_all(&scene, &connectors, &config).ok()?;
    let spacing = nudge::Config {
        separation: 2,
        max_separation: 3,
        ..nudge::Config::default()
    };
    let traces = nudge::nudge(scene.graph(), &boxes, &routing.routes, &spacing).routes;

    Some((links.to_vec(), traces))
}

/// Carves the inside of `room` as floor.
fn carve_room(dungeon: &mut DungeonGrid, room: &Room) {
    for y in room.y0 + 1..room.y1 {
        for x in room.x0 + 1..room.x1 {
            dungeon.set(GridCoord2D::new(x, y), TileType::Floor);
        }
    }
}

/// Carves an orthogonal polyline as a one-tile corridor. Points off the map are clamped
/// onto its edge, so a trace that the router or the nudging pushed against the frame still
/// joins its doors.
fn carve_trace(dungeon: &mut DungeonGrid, trace: &[Point]) {
    let (width, height) = (dungeon.width(), dungeon.height());
    let clamp = |value: i32, size: usize| usize::try_from(value).unwrap_or(0).min(size - 1);
    let tile = |p: &Point| GridCoord2D::new(clamp(p.x, width), clamp(p.y, height));
    for pair in trace.windows(2) {
        for coord in line4(tile(&pair[0]), tile(&pair[1])) {
            dungeon.set(coord, TileType::Floor);
        }
    }
}

/// Returns a tile coordinate as a router coordinate.
fn coordinate(value: usize) -> i32 {
    i32::try_from(value).expect("map sizes fit in i32")
}
