//! Block-subdivision cities: recursive splits become roads, the leaves become blocks.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use super::{CityGrid, CityTile, RoadClass};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use crate::grid_rect::GridRect;
use crate::noise::Noise;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

/// A block-subdivision city (GTA1/2 look): the map is split recursively along alternating
/// axes, each split laying a road across its rectangle; the deeper the split, the narrower
/// the road (arterial, street, then alley). The leaves become blocks: a building per lot,
/// sometimes a park or a plaza. Streets and arterials get sidewalks. An optional river
/// meanders across the map, with the roads crossing it as bridges.
///
/// Since the axes alternate, every road ends on the road that split its parent rectangle,
/// so the road network is always connected.
///
/// # Examples
///
/// ```
/// use amaze::city::{BlockCity, CityTile};
///
/// let city = BlockCity::new(4).with_river(true).generate(96, 64);
/// assert!(city.iter().any(|(_, tile)| tile == CityTile::Water));
/// assert!(city.road_graph().edges.len() > 10);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockCity {
    /// Seed of the random number generator.
    seed: u64,
    /// Smallest block side in tiles; rectangles are not split below twice this.
    min_block: usize,
    /// Chance that a block becomes a park.
    park_share: f64,
    /// Chance that a block becomes a plaza.
    plaza_share: f64,
    /// Whether a river crosses the map.
    river: bool,
}

/// Road class and width in tiles by split depth; deeper splits use the last entry.
const ROADS: [(RoadClass, usize); 4] = [
    (RoadClass::Arterial, 3),
    (RoadClass::Street, 2),
    (RoadClass::Street, 2),
    (RoadClass::Alley, 1),
];

impl BlockCity {
    /// Creates a generator with blocks at least 5 tiles wide, 10 % parks, 4 % plazas and
    /// no river, that always builds the same city for the same seed.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            min_block: 5,
            park_share: 0.1,
            plaza_share: 0.04,
            river: false,
        }
    }

    /// Sets the smallest block side in tiles, at least 2.
    #[must_use]
    pub const fn with_min_block(mut self, min_block: usize) -> Self {
        self.min_block = if min_block < 2 { 2 } else { min_block };
        self
    }

    /// Sets the chances that a block becomes a park or a plaza; each is clamped to
    /// `0..=1`, and their sum to at most 1.
    ///
    /// # Panics
    ///
    /// Panics when either share is NaN.
    #[must_use]
    pub fn with_open_space(mut self, park_share: f64, plaza_share: f64) -> Self {
        assert!(
            !park_share.is_nan() && !plaza_share.is_nan(),
            "the shares must be numbers"
        );
        self.park_share = park_share.clamp(0.0, 1.0);
        self.plaza_share = plaza_share.clamp(0.0, 1.0 - self.park_share);
        self
    }

    /// Sets whether a river crosses the map.
    #[must_use]
    pub const fn with_river(mut self, river: bool) -> Self {
        self.river = river;
        self
    }

    /// Generates a city `width` × `height` tiles large.
    #[must_use]
    pub fn generate(&self, width: usize, height: usize) -> CityGrid {
        let mut city = CityGrid::new(width, height);
        if width == 0 || height == 0 {
            return city;
        }

        let mut rng = StdRng::seed_from_u64(self.seed);
        let mut lots = 0;
        let whole = GridRect::new(GridCoord2D::new(0, 0), width, height);
        self.split(&mut city, whole, 0, width < height, &mut rng, &mut lots);

        add_sidewalks(&mut city);
        if self.river {
            self.add_river(&mut city);
        }

        city
    }

    /// Splits `rect` across `vertical` (a vertical road, splitting left from right) with a
    /// road for `depth`, then each side across the other axis; makes it a block when it is
    /// too small to split or, from depth 3 on, by chance.
    fn split(
        &self,
        city: &mut CityGrid,
        rect: GridRect,
        depth: usize,
        vertical: bool,
        rng: &mut StdRng,
        lots: &mut u32,
    ) {
        let (class, width) = ROADS[depth.min(ROADS.len() - 1)];
        let span = if vertical { rect.width } else { rect.height };
        let stop = depth >= 3 && rng.random_bool(0.2);
        if span < 2 * self.min_block + width || stop {
            self.fill_block(city, rect, rng, lots);
            return;
        }

        let jitter = (span - 2 * self.min_block - width) / 3;
        let middle = (span - width) / 2;
        let offset = rng.random_range(middle - jitter..=middle + jitter);
        let (road, before, after) = cut(rect, vertical, offset, width);
        road.coords()
            .for_each(|coord| city.set(coord, CityTile::Road(class)));
        self.split(city, before, depth + 1, !vertical, rng, lots);
        self.split(city, after, depth + 1, !vertical, rng, lots);
    }

    /// Fills a block: a park, a plaza, or one building with a new lot id and a random
    /// height.
    fn fill_block(&self, city: &mut CityGrid, rect: GridRect, rng: &mut StdRng, lots: &mut u32) {
        let roll: f64 = rng.random();
        let tile = if roll < self.park_share {
            CityTile::Park
        } else if roll < self.park_share + self.plaza_share {
            CityTile::Plaza
        } else {
            *lots += 1;
            CityTile::Building {
                lot: *lots,
                height: rng.random_range(1..=8),
            }
        };

        rect.coords().for_each(|coord| city.set(coord, tile));
    }

    /// Floods a meandering river, three tiles wide, from the left edge to the right; road
    /// tiles stay as bridges. Each column also covers the rows up to the previous column's
    /// middle, so steep bends stay unbroken.
    fn add_river(&self, city: &mut CityGrid) {
        let noise = Noise::new(self.seed ^ 0x5EED);
        let (width, height) = (city.width(), city.height());
        let (centre, amplitude) = (coordinate(height) / 2.0, coordinate(height) / 5.0);
        let mut previous = None;
        for x in 0..width {
            let wobble = noise.fractal(coordinate(x) * 0.02, 0.5, 2, Noise::perlin);
            let middle = to_index(wobble.mul_add(amplitude * 2.0, centre)).min(height - 1);
            let (low, high) =
                previous.map_or((middle, middle), |p: usize| (p.min(middle), p.max(middle)));
            for y in low.saturating_sub(1)..=(high + 1).min(height - 1) {
                let coord = GridCoord2D::new(x, y);
                if city.get(coord).and_then(CityTile::road).is_none() {
                    city.set(coord, CityTile::Water);
                }
            }

            previous = Some(middle);
        }
    }
}

#[cfg(feature = "std")]
impl Default for BlockCity {
    fn default() -> Self {
        Self::new(rand::random())
    }
}

/// Cuts `rect` at `offset` along its width (`vertical`) or height into the road strip,
/// `width` wide, and the parts before and after it.
fn cut(
    rect: GridRect,
    vertical: bool,
    offset: usize,
    width: usize,
) -> (GridRect, GridRect, GridRect) {
    let GridCoord2D { x, y } = rect.origin;
    if vertical {
        (
            GridRect::new(GridCoord2D::new(x + offset, y), width, rect.height),
            GridRect::new(rect.origin, offset, rect.height),
            GridRect::new(
                GridCoord2D::new(x + offset + width, y),
                rect.width - offset - width,
                rect.height,
            ),
        )
    } else {
        (
            GridRect::new(GridCoord2D::new(x, y + offset), rect.width, width),
            GridRect::new(rect.origin, rect.width, offset),
            GridRect::new(
                GridCoord2D::new(x, y + offset + width),
                rect.width,
                rect.height - offset - width,
            ),
        )
    }
}

/// Turns block tiles that touch a street, arterial or highway (corners included) into
/// sidewalk; alleys get none.
fn add_sidewalks(city: &mut CityGrid) {
    let wide = |tile: Option<CityTile>| {
        tile.and_then(CityTile::road)
            .is_some_and(|class| class < RoadClass::Alley)
    };
    let edges: Vec<GridCoord2D> = city
        .iter()
        .filter(|&(_, tile)| tile.road().is_none())
        .map(|(coord, _)| coord)
        .filter(|&coord| {
            (-1..=1_isize).any(|dy| {
                (-1..=1_isize).any(|dx| {
                    let x = coord.x.checked_add_signed(dx);
                    let y = coord.y.checked_add_signed(dy);
                    wide(x.zip(y).and_then(|(x, y)| city.get(GridCoord2D::new(x, y))))
                })
            })
        })
        .collect();

    edges
        .into_iter()
        .for_each(|coord| city.set(coord, CityTile::Sidewalk));
}

/// Converts a tile index to a coordinate.
fn coordinate(value: usize) -> f64 {
    #[expect(clippy::cast_precision_loss, reason = "map sizes are far below 2^52")]
    let value = value as f64;

    value
}

/// Converts a coordinate to a tile index, rounding; negative values give 0.
fn to_index(value: f64) -> usize {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the value is rounded, and negative values saturate to 0 as intended"
    )]
    let index = value.round() as usize;

    index
}
