//! Walled medieval towns: Voronoi wards inside a wall, roads from the gates to a market.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use super::geometry::{Point, coordinate};
use super::{CityGrid, CityTile, RoadClass};
use crate::grid_coord_2d::{GridCoord2D, line4};
use core::f64::consts::TAU;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

/// A walled medieval town after Watabou's generator, on tiles: ward seeds scattered in a
/// disc are relaxed with Lloyd's algorithm, every tile inside the town belongs to its
/// nearest seed, and streets run along the ward borders. A ring road runs inside a city
/// wall; gates let arterials through from the map's edge to a market plaza in the
/// central ward. Wards are split into building lots that grow taller towards the centre,
/// with now and then a park; outside the wall lies farmland.
///
/// # Examples
///
/// ```
/// use amaze::city::{CityTile, MedievalTown};
///
/// let town = MedievalTown::new(5).generate(80, 80);
/// assert!(town.iter().any(|(_, tile)| tile == CityTile::Wall));
/// assert!(town.iter().any(|(_, tile)| tile == CityTile::Plaza));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MedievalTown {
    /// Seed of the random number generator.
    seed: u64,
    /// Number of wards.
    wards: usize,
    /// Number of gates in the wall, each with an arterial.
    gates: usize,
    /// Rounds of Lloyd relaxation.
    relaxation: usize,
}

/// Side of a building lot in tiles.
const LOT: usize = 4;

impl MedievalTown {
    /// Creates a generator with 16 wards, 4 gates and 2 relaxation rounds, that always
    /// builds the same town for the same seed.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            wards: 16,
            gates: 4,
            relaxation: 2,
        }
    }

    /// Sets the number of wards, at least 1.
    #[must_use]
    pub const fn with_wards(mut self, wards: usize) -> Self {
        self.wards = if wards == 0 { 1 } else { wards };
        self
    }

    /// Sets the number of gates.
    #[must_use]
    pub const fn with_gates(mut self, gates: usize) -> Self {
        self.gates = gates;
        self
    }

    /// Sets the rounds of Lloyd relaxation; more give rounder, more even wards.
    #[must_use]
    pub const fn with_relaxation(mut self, relaxation: usize) -> Self {
        self.relaxation = relaxation;
        self
    }

    /// Builds a town on a map `width` × `height` tiles large; maps under 20 tiles on a side
    /// stay empty.
    #[must_use]
    pub fn generate(&self, width: usize, height: usize) -> CityGrid {
        let mut city = CityGrid::new(width, height);
        if width < 20 || height < 20 {
            return city;
        }

        let mut rng = StdRng::seed_from_u64(self.seed);
        let town = Town::new(width, height);
        let seeds = self.relax(&town, town.scatter(self.wards, &mut rng));
        let wards = town.label(&seeds);

        self.build(&mut city, &town, &wards, &mut rng);
        self.lay_main_roads(&mut city, &town, &mut rng);
        city
    }

    /// Moves every seed to the centre of its ward, `relaxation` times.
    fn relax(&self, town: &Town, mut seeds: Vec<Point>) -> Vec<Point> {
        for _ in 0..self.relaxation {
            let wards = town.label(&seeds);
            let mut sums = vec![(0.0, 0.0, 0.0_f64); seeds.len()];
            for (tile, ward) in town.tiles().zip(&wards) {
                if let Some(ward) = *ward {
                    let sum = &mut sums[ward];
                    *sum = (
                        sum.0 + coordinate(tile.x),
                        sum.1 + coordinate(tile.y),
                        sum.2 + 1.0,
                    );
                }
            }

            for (seed, &(x, y, count)) in seeds.iter_mut().zip(&sums) {
                if count > 0.0 {
                    *seed = Point::new(x / count, y / count);
                }
            }
        }

        seeds
    }

    /// Fills the map: farmland outside, the wall, the ring road inside it, streets along
    /// ward borders, the market in the central ward and lots everywhere else.
    fn build(&self, city: &mut CityGrid, town: &Town, wards: &[Option<usize>], rng: &mut StdRng) {
        let market = wards[town.index(town.centre_tile())];
        let parks: Vec<bool> = (0..self.wards).map(|_| rng.random_bool(0.12)).collect();
        for (tile, &ward) in town.tiles().zip(wards) {
            let distance = Point::of_tile(tile).distance(town.centre);
            let tile_type = match ward {
                _ if (town.radius..town.radius + 1.5).contains(&distance) => CityTile::Wall,
                None => CityTile::Park,
                Some(_) if distance >= town.radius - 1.5 => CityTile::Road(RoadClass::Street),
                Some(ward) if town.on_border(wards, tile, ward) => {
                    CityTile::Road(RoadClass::Street)
                }
                Some(ward) if Some(ward) == market => CityTile::Plaza,
                Some(ward) if parks[ward] => CityTile::Park,
                Some(ward) => lot(town, tile, ward, distance),
            };

            city.set(tile, tile_type);
        }
    }

    /// Lays an arterial through each gate, from the map's edge to the centre.
    fn lay_main_roads(&self, city: &mut CityGrid, town: &Town, rng: &mut StdRng) {
        let turn = rng.random_range(0.0..TAU);
        for gate in 0..self.gates {
            let angle = turn + TAU * coordinate(gate) / coordinate(self.gates);
            let edge = town.edge_towards(angle);
            for tile in line4(edge, town.centre_tile()) {
                city.set(tile, CityTile::Road(RoadClass::Arterial));
            }
        }
    }
}

#[cfg(feature = "std")]
impl Default for MedievalTown {
    fn default() -> Self {
        Self::new(rand::random())
    }
}

/// Returns the building at `tile` of `ward`: lots are `LOT`-tile squares per ward,
/// taller the nearer they stand to the centre.
fn lot(town: &Town, tile: GridCoord2D, ward: usize, distance: f64) -> CityTile {
    let lots_across = town.width / LOT + 1;
    let square = (tile.y / LOT) * lots_across + tile.x / LOT;
    let lot = u32::try_from(ward * lots_across * (town.height / LOT + 1) + square + 1)
        .unwrap_or(u32::MAX);
    let storeys = 1 + coordinate_index(
        (4.0 * (1.0 - distance / town.radius))
            .clamp(0.0, 4.0)
            .round(),
    );

    CityTile::Building {
        lot,
        height: u8::try_from(storeys).unwrap_or(1),
    }
}

/// The shape of the town on the map.
struct Town {
    /// Map width in tiles.
    width: usize,
    /// Map height in tiles.
    height: usize,
    /// Centre of the town.
    centre: Point,
    /// Radius of the wall's inner edge in tiles.
    radius: f64,
}

impl Town {
    /// Centres a town on a `width` × `height` map, its wall well inside the edge.
    fn new(width: usize, height: usize) -> Self {
        let (w, h) = (coordinate(width), coordinate(height));

        Self {
            width,
            height,
            centre: Point::new((w / 2.0).floor(), (h / 2.0).floor()),
            radius: w.min(h) * 0.38,
        }
    }

    /// Returns `count` ward seeds spread over the town in a sunflower pattern with jitter.
    fn scatter(&self, count: usize, rng: &mut StdRng) -> Vec<Point> {
        let golden = core::f64::consts::PI * (3.0 - 5.0_f64.sqrt());
        (0..count)
            .map(|i| {
                let r = self.radius * 0.9 * ((coordinate(i) + 0.5) / coordinate(count)).sqrt();
                let angle = golden * coordinate(i) + rng.random_range(-0.3..0.3);
                self.centre.towards(angle, r * rng.random_range(0.85..1.0))
            })
            .collect()
    }

    /// Returns, row by row, the nearest seed of every tile inside the wall, `None` outside.
    fn label(&self, seeds: &[Point]) -> Vec<Option<usize>> {
        self.tiles()
            .map(|tile| {
                let point = Point::of_tile(tile);
                (point.distance(self.centre) < self.radius).then(|| {
                    (0..seeds.len()).min_by(|&a, &b| {
                        seeds[a]
                            .distance(point)
                            .total_cmp(&seeds[b].distance(point))
                    })
                })?
            })
            .collect()
    }

    /// Returns whether one of the eight neighbours of `tile` lies in a ward with a lower
    /// index. Only the higher ward marks the border, so streets are one tile wide; with
    /// diagonal neighbours included, staircase borders stay joined along edges.
    fn on_border(&self, wards: &[Option<usize>], tile: GridCoord2D, ward: usize) -> bool {
        (-1..=1_isize).any(|dy| {
            (-1..=1_isize).any(|dx| {
                let (Some(x), Some(y)) =
                    (tile.x.checked_add_signed(dx), tile.y.checked_add_signed(dy))
                else {
                    return false;
                };

                x < self.width
                    && y < self.height
                    && wards[y * self.width + x].is_some_and(|other| other < ward)
            })
        })
    }

    /// Returns every tile of the map, row by row.
    fn tiles(&self) -> impl Iterator<Item = GridCoord2D> + use<> {
        let width = self.width;

        (0..self.height).flat_map(move |y| (0..width).map(move |x| GridCoord2D::new(x, y)))
    }

    /// Returns the index of `tile` in row-by-row order.
    const fn index(&self, tile: GridCoord2D) -> usize {
        tile.y * self.width + tile.x
    }

    /// Returns the tile where a ray from the centre at `angle` leaves the map.
    fn edge_towards(&self, angle: f64) -> GridCoord2D {
        let (dx, dy) = (angle.cos(), angle.sin());
        let exit = |d: f64, from: f64, size: usize| match d {
            d if d > 1e-9 => (coordinate(size - 1) - from) / d,
            d if d < -1e-9 => -from / d,
            _ => f64::INFINITY,
        };
        let t = exit(dx, self.centre.x, self.width).min(exit(dy, self.centre.y, self.height));

        self.clamp(Point::new(
            dx.mul_add(t, self.centre.x),
            dy.mul_add(t, self.centre.y),
        ))
    }

    /// Returns the tile at the centre.
    fn centre_tile(&self) -> GridCoord2D {
        self.clamp(self.centre)
    }

    /// Returns the tile nearest to `point`, clamped onto the map.
    fn clamp(&self, point: Point) -> GridCoord2D {
        let clamp =
            |v: f64, size: usize| coordinate_index(v.round().clamp(0.0, coordinate(size - 1)));

        GridCoord2D::new(clamp(point.x, self.width), clamp(point.y, self.height))
    }
}

/// Converts a rounded coordinate inside the map to a tile index.
fn coordinate_index(value: f64) -> usize {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "callers clamp the value onto the map first"
    )]
    let index = value as usize;

    index
}
