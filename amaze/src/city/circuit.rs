//! Circuit-board trace networks: nets between chip pins routed around the chips.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use super::{CityGrid, CityTile, RoadClass};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D, line4};
use connector_routing::{Connector, DirSet, Point, Port, PortId, Rect, Scene, global, nudge};
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{RngExt, SeedableRng};

/// A chip on the board: a rectangle with pins on its sides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Chip {
    /// Left column of the chip's outline.
    x0: usize,
    /// Top row of the chip's outline.
    y0: usize,
    /// Right column of the chip's outline.
    x1: usize,
    /// Bottom row of the chip's outline.
    y1: usize,
}

impl Chip {
    /// Returns whether the chip, grown by `gap` tiles, overlaps `other`.
    const fn crowds(&self, other: &Self, gap: usize) -> bool {
        self.x0 <= other.x1 + gap
            && other.x0 <= self.x1 + gap
            && self.y0 <= other.y1 + gap
            && other.y0 <= self.y1 + gap
    }

    /// Returns the pins on the outline, every other tile and away from the corners, each
    /// with the direction its trace leaves in.
    fn pins(&self) -> Vec<(GridCoord2D, DirSet)> {
        let horizontal = (self.x0 + 2..self.x1 - 1).step_by(2);
        let vertical = (self.y0 + 2..self.y1 - 1).step_by(2);

        // `connector-routing` points y up, so leaving through the top row is "down".
        horizontal
            .clone()
            .map(|x| (GridCoord2D::new(x, self.y0), DirSet::DOWN))
            .chain(horizontal.map(|x| (GridCoord2D::new(x, self.y1), DirSet::UP)))
            .chain(
                vertical
                    .clone()
                    .map(|y| (GridCoord2D::new(self.x0, y), DirSet::LEFT)),
            )
            .chain(vertical.map(|y| (GridCoord2D::new(self.x1, y), DirSet::RIGHT)))
            .collect()
    }
}

/// A circuit board for a TRON or PCB look: chips (rectangles with pins on their sides)
/// are scattered over the board, and nets join pins of different chips. All nets are
/// routed at once with [`connector_routing`]: orthogonal routes over the visibility graph
/// of the chips, negotiated congestion with rip-up and reroute, then nudging that pulls
/// parallel traces apart. Chips become buildings, pins plazas (pads), traces streets.
///
/// Needs the `circuit` feature.
///
/// # Examples
///
/// ```
/// use amaze::city::{CircuitBoard, CityTile};
///
/// let board = CircuitBoard::new(1).generate(96, 64);
/// assert!(board.iter().any(|(_, tile)| tile.road().is_some()));
/// assert!(board.iter().any(|(_, tile)| tile == CityTile::Plaza));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CircuitBoard {
    /// Seed of the random number generator.
    seed: u64,
    /// Number of chips to try to place.
    chips: usize,
    /// Number of nets to route.
    nets: usize,
}

impl CircuitBoard {
    /// Creates a board with up to 10 chips and 24 nets that always comes out the same for
    /// the same seed.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            chips: 10,
            nets: 24,
        }
    }

    /// Sets the number of chips to try to place.
    #[must_use]
    pub const fn with_chips(mut self, chips: usize) -> Self {
        self.chips = chips;
        self
    }

    /// Sets the number of nets; fewer are routed when the chips run out of pins.
    #[must_use]
    pub const fn with_nets(mut self, nets: usize) -> Self {
        self.nets = nets;
        self
    }

    /// Lays out and routes a board `width` × `height` tiles large; boards under 16 tiles on
    /// a side stay empty, and a board whose nets cannot all be routed keeps its chips only.
    #[must_use]
    pub fn generate(&self, width: usize, height: usize) -> CityGrid {
        let mut city = CityGrid::new(width, height);
        if width < 16 || height < 16 {
            return city;
        }

        let mut rng = StdRng::seed_from_u64(self.seed);
        let chips = self.place_chips(width, height, &mut rng);
        let nets = self.pick_nets(&chips, &mut rng);
        for (lot, chip) in (1..).zip(&chips) {
            draw_chip(&mut city, chip, lot);
        }

        let Some(traces) = route(&chips, &nets, width, height) else {
            return city;
        };

        for trace in &traces {
            draw_trace(&mut city, trace);
        }

        for &(a, b) in &nets {
            city.set(a.0, CityTile::Plaza);
            city.set(b.0, CityTile::Plaza);
        }

        city
    }

    /// Scatters up to `chips` chips, each at least three tiles from the others and the
    /// board's edge.
    fn place_chips(&self, width: usize, height: usize, rng: &mut StdRng) -> Vec<Chip> {
        let mut chips: Vec<Chip> = Vec::new();
        for _ in 0..self.chips.saturating_mul(20) {
            if chips.len() >= self.chips {
                break;
            }

            let (w, h) = (rng.random_range(6..=12), rng.random_range(5..=9));
            if width <= w + 8 || height <= h + 8 {
                continue;
            }

            let (x0, y0) = (
                rng.random_range(4..width - w - 4),
                rng.random_range(4..height - h - 4),
            );
            let chip = Chip {
                x0,
                y0,
                x1: x0 + w,
                y1: y0 + h,
            };
            if chips.iter().all(|other| !chip.crowds(other, 3)) {
                chips.push(chip);
            }
        }

        chips
    }

    /// Picks up to `nets` pairs of free pins on different chips.
    fn pick_nets(&self, chips: &[Chip], rng: &mut StdRng) -> Vec<Net> {
        let mut pins: Vec<(usize, (GridCoord2D, DirSet))> = chips
            .iter()
            .enumerate()
            .flat_map(|(index, chip)| chip.pins().into_iter().map(move |pin| (index, pin)))
            .collect();
        pins.shuffle(rng);

        let mut nets = Vec::new();
        while nets.len() < self.nets {
            let Some((chip, a)) = pins.pop() else {
                break;
            };
            let Some(position) = pins.iter().position(|&(other, _)| other != chip) else {
                break;
            };

            nets.push((a, pins.swap_remove(position).1));
        }

        nets
    }
}

#[cfg(feature = "std")]
impl Default for CircuitBoard {
    fn default() -> Self {
        Self::new(rand::random())
    }
}

/// A net: two pins with the directions their traces leave in.
type Net = ((GridCoord2D, DirSet), (GridCoord2D, DirSet));

/// Routes every net around the chips inside a frame along the board's edge, and returns
/// the nudged traces as polylines, or `None` when routing fails.
fn route(chips: &[Chip], nets: &[Net], width: usize, height: usize) -> Option<Vec<Vec<Point>>> {
    let (w, h) = (coordinate(width) - 1, coordinate(height) - 1);
    let frame = [
        Rect::new(-3, -3, w + 3, 0),
        Rect::new(-3, h, w + 3, h + 3),
        Rect::new(-3, 0, 0, h),
        Rect::new(w, 0, w + 3, h),
    ];
    let boxes: Vec<Rect> = chips
        .iter()
        .map(|c| {
            Rect::new(
                coordinate(c.x0),
                coordinate(c.y0),
                coordinate(c.x1),
                coordinate(c.y1),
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
    let connectors: Vec<Connector<PortId>> = nets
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

    Some(nudge::nudge(scene.graph(), &boxes, &routing.routes, &spacing).routes)
}

/// Draws the inside of `chip` as building `lot` and its outline as board.
fn draw_chip(city: &mut CityGrid, chip: &Chip, lot: u32) {
    for y in chip.y0 + 1..chip.y1 {
        for x in chip.x0 + 1..chip.x1 {
            city.set(
                GridCoord2D::new(x, y),
                CityTile::Building { lot, height: 1 },
            );
        }
    }
}

/// Draws an orthogonal polyline as street tiles.
fn draw_trace(city: &mut CityGrid, trace: &[Point]) {
    let (width, height) = (city.width(), city.height());
    let tile = |p: &Point| {
        let x = usize::try_from(p.x).ok().filter(|&x| x < width)?;
        let y = usize::try_from(p.y).ok().filter(|&y| y < height)?;
        Some(GridCoord2D::new(x, y))
    };

    for pair in trace.windows(2) {
        if let (Some(a), Some(b)) = (tile(&pair[0]), tile(&pair[1])) {
            for coord in line4(a, b) {
                city.set(coord, CityTile::Road(RoadClass::Street));
            }
        }
    }
}

/// Converts a tile index to a routing coordinate.
fn coordinate(value: usize) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}
