//! Room shapes for accretion: rectangles, crosses, circles and cave blobs.

use crate::automaton::{CellularAutomaton, Rule};
use crate::grid_coord_2d::GridCoord2D;
use crate::prelude_alloc::*;
use crate::topology::{Square8Topology, Topology};
use rand::rngs::StdRng;
use rand::{Rng, RngExt};

/// The shape of a room, picked at random for every accretion attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomShape {
    /// A rectangle of 3 to 9 by 3 to 7 tiles.
    Rectangle,
    /// Two crossing bars, 3 tiles thick and 5 to 9 long.
    Cross,
    /// A disc of radius 2 to 4.
    Circle,
    /// An organic blob grown by the cave cellular automaton.
    Cave,
}

impl RoomShape {
    /// Every shape, for picking one at random.
    pub const ALL: [Self; 4] = [Self::Rectangle, Self::Cross, Self::Circle, Self::Cave];

    /// Returns the tiles of a random room of this shape, as offsets from its bounding box's
    /// top-left corner. Never empty.
    #[must_use]
    pub fn tiles(self, rng: &mut StdRng) -> Vec<GridCoord2D> {
        match self {
            Self::Rectangle => rectangle(rng.random_range(3..=9), rng.random_range(3..=7), 0, 0),
            Self::Cross => cross(rng.random_range(5..=9), rng.random_range(5..=9)),
            Self::Circle => circle(rng.random_range(2..=4)),
            Self::Cave => cave(rng),
        }
    }
}

/// Returns the tiles of a `width` × `height` rectangle at `(x, y)`.
fn rectangle(width: usize, height: usize, x: usize, y: usize) -> Vec<GridCoord2D> {
    (y..y + height)
        .flat_map(|row| (x..x + width).map(move |column| GridCoord2D::new(column, row)))
        .collect()
}

/// Returns a horizontal bar `across` long and a vertical bar `down` long, both 3 thick and
/// crossing at their centres.
fn cross(across: usize, down: usize) -> Vec<GridCoord2D> {
    let (centre_x, centre_y) = (across / 2, down / 2);
    let mut tiles = rectangle(across, 3, 0, centre_y - 1);
    tiles.extend(rectangle(3, down, centre_x - 1, 0));
    tiles.sort_unstable_by_key(|t| (t.y, t.x));
    tiles.dedup();

    tiles
}

/// Returns a disc of `radius` around its centre tile.
fn circle(radius: usize) -> Vec<GridCoord2D> {
    let size = 2 * radius + 1;
    let limit = radius * radius + radius;

    rectangle(size, size, 0, 0)
        .into_iter()
        .filter(|t| t.x.abs_diff(radius).pow(2) + t.y.abs_diff(radius).pow(2) <= limit)
        .collect()
}

/// Returns the open cells of a small cave automaton, joined into one region; falls back to a
/// circle when the automaton fills up.
fn cave(rng: &mut StdRng) -> Vec<GridCoord2D> {
    let (width, height) = (rng.random_range(8..=12), rng.random_range(6..=10));
    let topology = Square8Topology::new(width, height);
    let mut automaton = CellularAutomaton::random(topology, Rule::CAVE, rng.next_u64(), 0.45);
    automaton.run(6);
    automaton.connect_open_regions();

    let tiles: Vec<GridCoord2D> = automaton
        .topology()
        .cells()
        .filter(|&cell| !automaton.is_alive(cell))
        .map(|cell| GridCoord2D::new(cell % width, cell / width))
        .collect();
    if tiles.len() < 6 {
        return circle(2);
    }

    to_origin(tiles)
}

/// Shifts `tiles` so their bounding box starts at `(0, 0)`.
fn to_origin(tiles: Vec<GridCoord2D>) -> Vec<GridCoord2D> {
    let min_x = tiles.iter().map(|t| t.x).min().unwrap_or(0);
    let min_y = tiles.iter().map(|t| t.y).min().unwrap_or(0);

    tiles
        .into_iter()
        .map(|t| GridCoord2D::new(t.x - min_x, t.y - min_y))
        .collect()
}
