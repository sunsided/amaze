//! Agent-based land-use growth: a village grows into a zoned city, tick by tick.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use super::{CityGrid, CityTile, RoadClass};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

/// What a developed tile is used for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Zone {
    /// Homes: low buildings that like parks and homes and shun industry.
    Residential,
    /// Shops and offices: tall buildings that want many homes nearby and busy junctions.
    Commercial,
    /// Factories and depots: wide, low lots far from homes.
    Industrial,
    /// Green space, laid out among homes.
    Park,
}

/// A grown city: its tiles and the land use of every developed tile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZonedCity {
    /// The tiles: roads, buildings (taller where land use is denser) and parks.
    pub city: CityGrid,
    /// The zone of each tile, row by row; `None` for roads and open land.
    pub zones: Vec<Option<Zone>>,
}

impl ZonedCity {
    /// Returns the zone at `coord`, or `None` for roads, open land and tiles off the map.
    #[must_use]
    pub fn zone(&self, coord: GridCoord2D) -> Option<Zone> {
        let width = self.city.width();
        if coord.x >= width || coord.y >= self.city.height() {
            return None;
        }

        self.zones.get(coord.y * width + coord.x).copied().flatten()
    }
}

/// Agent-based city growth from a village to a town, after the developer agents of
/// Lechner et al. (*Procedural city modeling*) and the land-use and transport rewards of
/// dos Santos, Aranha and de Carvalho (*Agent-based procedural city generation with LUTI
/// models*, 2022).
///
/// The city starts as a crossroads of arterials. Every tick, road agents branch new
/// streets off existing roads, at least three tiles from parallel ones, and developer
/// agents each try a few empty lots along a road and build on the one they like best:
/// homes near homes and parks and away from industry, shops where many homes are near
/// and roads meet, industry far from homes. Each tick builds homes, shops, industry and
/// parks in the ratio 6 : 2 : 1 : 1. Buildings get taller as their surroundings fill up.
///
/// Growth for `n` ticks is a prefix of growth for `n + 1`, so increasing the tick count
/// animates the city's history.
///
/// # Examples
///
/// ```
/// use amaze::city::{LandUseGrowth, Zone};
///
/// let town = LandUseGrowth::new(3).with_ticks(40).generate(64, 48);
/// let homes = town.zones.iter().filter(|z| **z == Some(Zone::Residential)).count();
/// let shops = town.zones.iter().filter(|z| **z == Some(Zone::Commercial)).count();
/// assert!(homes > shops && shops > 0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LandUseGrowth {
    /// Seed of the agents' choices.
    seed: u64,
    /// Ticks to grow.
    ticks: usize,
}

/// The developers of one tick, in the order they build.
const DEVELOPERS: [Zone; 10] = [
    Zone::Residential,
    Zone::Commercial,
    Zone::Residential,
    Zone::Residential,
    Zone::Industrial,
    Zone::Residential,
    Zone::Commercial,
    Zone::Residential,
    Zone::Park,
    Zone::Residential,
];

/// Road agents per tick.
const ROAD_AGENTS: usize = 3;

/// Lots a developer looks at before building on the best.
const CANDIDATES: usize = 8;

/// Radius in tiles within which neighbours count for a lot's reward.
const RADIUS: usize = 6;

/// The state of the growing city.
struct Growth {
    /// The tiles.
    city: CityGrid,
    /// The zone of each tile, row by row.
    zones: Vec<Option<Zone>>,
    /// The lot of each building tile, row by row.
    lots: Vec<Option<u32>>,
    /// The next lot id.
    next_lot: u32,
}

impl LandUseGrowth {
    /// Creates a growth of 60 ticks that always gives the same city for the same seed.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self { seed, ticks: 60 }
    }

    /// Sets the number of ticks to grow.
    #[must_use]
    pub const fn with_ticks(mut self, ticks: usize) -> Self {
        self.ticks = ticks;
        self
    }

    /// Grows a city on a `width × height` map. Maps under 9 tiles on a side stay empty.
    #[must_use]
    pub fn generate(&self, width: usize, height: usize) -> ZonedCity {
        let mut growth = Growth::new(width, height);
        if width < 9 || height < 9 {
            return growth.finish();
        }

        growth.lay_crossroads();
        let mut rng = StdRng::seed_from_u64(self.seed);
        for _ in 0..self.ticks {
            for _ in 0..ROAD_AGENTS {
                growth.branch_street(&mut rng);
            }

            for zone in DEVELOPERS {
                growth.develop(zone, &mut rng);
            }
        }

        growth.finish()
    }
}

#[cfg(feature = "std")]
impl Default for LandUseGrowth {
    fn default() -> Self {
        Self::new(rand::random())
    }
}

impl Growth {
    /// Creates an empty map.
    fn new(width: usize, height: usize) -> Self {
        Self {
            city: CityGrid::new(width, height),
            zones: vec![None; width * height],
            lots: vec![None; width * height],
            next_lot: 0,
        }
    }

    /// Returns the map's width.
    fn width(&self) -> usize {
        self.city.width()
    }

    /// Returns the map's height.
    fn height(&self) -> usize {
        self.city.height()
    }

    /// Returns whether `(x, y)` lies on the map and holds a road.
    fn is_road(&self, x: isize, y: isize) -> bool {
        self.tile(x, y).is_some_and(|tile| tile.road().is_some())
    }

    /// Returns the tile at `(x, y)`, or `None` off the map.
    fn tile(&self, x: isize, y: isize) -> Option<CityTile> {
        let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);

        self.city.get(GridCoord2D::new(x, y))
    }

    /// Lays two arterials crossing at the centre, half the map long each.
    fn lay_crossroads(&mut self) {
        let (width, height) = (self.width(), self.height());
        let (cx, cy) = (width / 2, height / 2);
        for x in width / 4..=width * 3 / 4 {
            self.city
                .set(GridCoord2D::new(x, cy), CityTile::Road(RoadClass::Arterial));
        }

        for y in height / 4..=height * 3 / 4 {
            self.city
                .set(GridCoord2D::new(cx, y), CityTile::Road(RoadClass::Arterial));
        }
    }

    /// Lets one road agent branch a street off a random road tile: straight on through
    /// empty land, stopping at the edge, at developed land, before running alongside a
    /// road, or when it meets one (joining it). Streets under 3 tiles are not built.
    fn branch_street(&mut self, rng: &mut StdRng) {
        let roads: Vec<(isize, isize)> = self
            .city
            .iter()
            .filter(|(_, tile)| tile.road().is_some())
            .map(|(c, _)| (signed(c.x), signed(c.y)))
            .collect();
        let (x, y) = roads[rng.random_range(0..roads.len())];
        let (dx, dy) = [(0, -1), (1, 0), (0, 1), (-1, 0)][rng.random_range(0..4)];

        let path = self.trace_street(x, y, dx, dy, rng.random_range(6..=14));
        if path.len() >= 3 {
            for (x, y) in path {
                self.city
                    .set(coord(x, y), CityTile::Road(RoadClass::Street));
            }
        }
    }

    /// Returns the tiles of a street from beside `(x, y)` heading `(dx, dy)` for at most
    /// `length` tiles; empty when the first tile is not free.
    fn trace_street(
        &self,
        x: isize,
        y: isize,
        dx: isize,
        dy: isize,
        length: usize,
    ) -> Vec<(isize, isize)> {
        let mut path = Vec::new();
        for step in 1..=signed(length) {
            let (px, py) = (x + dx * step, y + dy * step);
            if self.is_road(px, py) {
                // Meeting a road on the first step would only double the road beside it.
                if step > 1 {
                    path.push((px, py));
                }

                break;
            }

            let free = self.tile(px, py) == Some(CityTile::Empty) && self.inside_border(px, py);
            let crowded = (1..=2).any(|side| {
                self.is_road(px + dy * side, py + dx * side)
                    || self.is_road(px - dy * side, py - dx * side)
            });
            if !free || (crowded && step > 1) {
                break;
            }

            path.push((px, py));
        }

        path
    }

    /// Returns whether `(x, y)` lies at least one tile inside the map's edge.
    fn inside_border(&self, x: isize, y: isize) -> bool {
        x > 0 && y > 0 && x < signed(self.width()) - 1 && y < signed(self.height()) - 1
    }

    /// Lets one developer of `zone` look at a few lots along roads and build on the one
    /// with the best reward; nothing when no lot fits.
    fn develop(&mut self, zone: Zone, rng: &mut StdRng) {
        let frontage: Vec<GridCoord2D> = self
            .city
            .iter()
            .filter(|&(c, tile)| tile == CityTile::Empty && self.touches_road(c))
            .map(|(c, _)| c)
            .collect();
        if frontage.is_empty() {
            return;
        }

        let side = if zone == Zone::Industrial { 3 } else { 2 };
        let best = (0..CANDIDATES)
            .filter_map(|_| self.lot_at(frontage[rng.random_range(0..frontage.len())], side))
            .map(|lot| (self.reward(zone, &lot), lot))
            .max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, lot)) = best {
            self.build(zone, &lot);
        }
    }

    /// Returns whether a road lies beside `coord`.
    fn touches_road(&self, coord: GridCoord2D) -> bool {
        let (x, y) = (signed(coord.x), signed(coord.y));

        [(0, -1), (1, 0), (0, 1), (-1, 0)]
            .into_iter()
            .any(|(dx, dy)| self.is_road(x + dx, y + dy))
    }

    /// Returns a `side × side` lot of empty tiles with `corner` as one of its corners, or
    /// `None` when no orientation fits.
    fn lot_at(&self, corner: GridCoord2D, side: usize) -> Option<Vec<GridCoord2D>> {
        let (x, y) = (signed(corner.x), signed(corner.y));
        let reach = signed(side) - 1;

        [(1, 1), (-1, 1), (1, -1), (-1, -1)]
            .into_iter()
            .find_map(|(sx, sy)| {
                let tiles: Vec<(isize, isize)> = (0..=reach)
                    .flat_map(|i| (0..=reach).map(move |j| (x + sx * i, y + sy * j)))
                    .collect();
                tiles
                    .iter()
                    .all(|&(tx, ty)| self.tile(tx, ty) == Some(CityTile::Empty))
                    .then(|| tiles.iter().map(|&(tx, ty)| coord(tx, ty)).collect())
            })
    }

    /// Returns how much a developer of `zone` likes `lot`, from the zones and junctions
    /// within [`RADIUS`] of its first tile.
    #[expect(clippy::cast_precision_loss, reason = "neighbour counts are small")]
    fn reward(&self, zone: Zone, lot: &[GridCoord2D]) -> f64 {
        let near = self.neighbourhood(lot[0]);
        let [homes, shops, industry, parks] = near.zones.map(|count| count as f64);
        let centre = self.centrality(lot[0]);

        match zone {
            Zone::Residential => homes + 2.0 * parks - 4.0 * industry + 0.5 * shops + 10.0 * centre,
            Zone::Commercial => homes + 6.0 * near.junctions as f64 - shops + 30.0 * centre,
            Zone::Industrial => -3.0 * homes - shops + industry - 20.0 * centre,
            Zone::Park => homes - 3.0 * parks - 2.0 * industry,
        }
    }

    /// Returns 1 at the map's centre, falling to 0 at its corners.
    #[expect(clippy::cast_precision_loss, reason = "map sizes are small")]
    fn centrality(&self, at: GridCoord2D) -> f64 {
        let (cx, cy) = (self.width() as f64 / 2.0, self.height() as f64 / 2.0);
        let (dx, dy) = ((at.x as f64 - cx) / cx, (at.y as f64 - cy) / cy);

        1.0 - (dx.hypot(dy) / core::f64::consts::SQRT_2).min(1.0)
    }

    /// Counts zones and road junctions within [`RADIUS`] of `at`.
    fn neighbourhood(&self, at: GridCoord2D) -> Neighbourhood {
        let mut near = Neighbourhood::default();
        let (x0, y0) = (at.x.saturating_sub(RADIUS), at.y.saturating_sub(RADIUS));
        let (x1, y1) = (
            (at.x + RADIUS).min(self.width() - 1),
            (at.y + RADIUS).min(self.height() - 1),
        );
        for y in y0..=y1 {
            for x in x0..=x1 {
                if let Some(zone) = self.zones[y * self.width() + x] {
                    near.zones[zone as usize] += 1;
                }

                let coord = GridCoord2D::new(x, y);
                if self
                    .city
                    .road_mask(coord)
                    .is_some_and(|mask| mask.count_ones() >= 3)
                {
                    near.junctions += 1;
                }
            }
        }

        near
    }

    /// Builds `zone` on `lot`.
    fn build(&mut self, zone: Zone, lot: &[GridCoord2D]) {
        let id = self.next_lot;
        self.next_lot += 1;
        for &coord in lot {
            let cell = coord.y * self.width() + coord.x;
            self.zones[cell] = Some(zone);
            self.lots[cell] = Some(id);
            let tile = if zone == Zone::Park {
                CityTile::Park
            } else {
                CityTile::Building { lot: id, height: 1 }
            };
            self.city.set(coord, tile);
        }
    }

    /// Raises every building by the density around it and returns the city.
    fn finish(mut self) -> ZonedCity {
        let width = self.width();
        for cell in 0..self.zones.len() {
            let (Some(zone), Some(lot)) = (self.zones[cell], self.lots[cell]) else {
                continue;
            };

            let coord = GridCoord2D::new(cell % width, cell / width);
            let near = self.neighbourhood(coord);
            let developed: usize = near.zones.iter().sum();
            let height = match zone {
                Zone::Commercial => 2 + developed / 12,
                Zone::Residential => 1 + developed / 40,
                _ => 1,
            };
            let height = u8::try_from(height).unwrap_or(u8::MAX);
            self.city.set(coord, CityTile::Building { lot, height });
        }

        ZonedCity {
            city: self.city,
            zones: self.zones,
        }
    }
}

/// What lies around a tile.
#[derive(Debug, Default)]
struct Neighbourhood {
    /// Tiles per zone, in [`Zone`] order.
    zones: [usize; 4],
    /// Road tiles where three or more roads meet.
    junctions: usize,
}

/// Converts a map coordinate to a signed one for stepping.
fn signed(value: usize) -> isize {
    isize::try_from(value).expect("map sizes fit in isize")
}

/// Converts a signed position known to lie on the map back to a coordinate.
fn coord(x: isize, y: isize) -> GridCoord2D {
    GridCoord2D::new(
        usize::try_from(x).expect("on the map"),
        usize::try_from(y).expect("on the map"),
    )
}
