//! Lots and building footprints inside city blocks.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use super::geometry::{Point, coordinate};
use super::{CityGrid, CityTile, SLOTS};
use crate::collections::{BTreeMap, VecDeque};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use crate::noise::Noise;

/// Splits the blocks of a [`CityGrid`] into building lots: every 4-connected group of
/// building or empty tiles is a block. Its *frontage*, the tiles beside a road or sidewalk,
/// is cut into runs about `width` tiles long, one per lot, and every other block tile joins
/// the lot whose frontage is nearest through the block. So every lot reaches the street.
/// Lots of at least `courtyard` tiles get a green courtyard where they are three tiles
/// thick. Heights rise towards the map's centre, with noise.
///
/// # Examples
///
/// ```
/// use amaze::city::{BlockCity, CityTile, Lots};
///
/// let mut city = BlockCity::new(2).generate(96, 64);
/// let lots = Lots::new(2).apply(&mut city);
/// assert!(lots > 100);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lots {
    /// Seed of the height noise.
    seed: u64,
    /// Length of a lot's frontage in tiles.
    width: usize,
    /// Least lot size in tiles that gets a courtyard.
    courtyard: usize,
}

impl Lots {
    /// Creates a subdivision with frontages of 4 tiles and courtyards in lots of 40 tiles
    /// or more.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            width: 4,
            courtyard: 40,
        }
    }

    /// Sets the length of a lot's frontage in tiles, at least 1.
    #[must_use]
    pub const fn with_width(mut self, width: usize) -> Self {
        self.width = if width == 0 { 1 } else { width };
        self
    }

    /// Sets the least lot size in tiles that gets a courtyard.
    #[must_use]
    pub const fn with_courtyard(mut self, courtyard: usize) -> Self {
        self.courtyard = courtyard;
        self
    }

    /// Splits the blocks of `city` into lots of buildings and returns the number of lots.
    /// Blocks without frontage are left alone.
    pub fn apply(&self, city: &mut CityGrid) -> usize {
        let lots = self.assign(city);
        let mut sizes: BTreeMap<u32, usize> = BTreeMap::new();
        lots.iter()
            .flatten()
            .for_each(|&lot| *sizes.entry(lot).or_default() += 1);

        let noise = Noise::new(self.seed);
        let width = city.width();
        for (index, lot) in lots.iter().enumerate() {
            let Some(lot) = *lot else {
                continue;
            };

            let tile = GridCoord2D::new(index % width, index / width);
            let courtyard = sizes[&lot] >= self.courtyard && is_inner(&lots, width, tile, lot);
            let building = CityTile::Building {
                lot,
                height: self.height(city, &noise, tile, lot),
            };
            city.set(tile, if courtyard { CityTile::Park } else { building });
        }

        sizes.len()
    }

    /// Returns, row by row, the lot of every block tile that has frontage, numbered from 1.
    fn assign(&self, city: &CityGrid) -> Vec<Option<u32>> {
        let width = city.width();
        let mut lots: Vec<Option<u32>> = vec![None; width * city.height()];
        let mut queue = VecDeque::new();
        let mut runs: BTreeMap<(usize, usize), u32> = BTreeMap::new();
        for (tile, _) in city.iter().filter(|&(_, t)| is_block(t)) {
            if is_frontage(city, tile) {
                let run = (tile.x / self.width, tile.y / self.width);
                let next = u32::try_from(runs.len() + 1).unwrap_or(u32::MAX);
                let lot = *runs.entry(run).or_insert(next);
                lots[tile.y * width + tile.x] = Some(lot);
                queue.push_back(tile);
            }
        }

        // Grow every lot from its frontage through its block, nearest frontage first.
        while let Some(at) = queue.pop_front() {
            let lot = lots[at.y * width + at.x];
            for next in (0..SLOTS).filter_map(|slot| city.neighbour(at, slot)) {
                let index = next.y * width + next.x;
                if lots[index].is_none() && city.get(next).is_some_and(is_block) {
                    lots[index] = lot;
                    queue.push_back(next);
                }
            }
        }

        renumber_split_runs(city, &mut lots);
        lots
    }

    /// Returns the storeys of `lot` at `tile`: up to 6 near the centre, 1 at the edge, give
    /// or take one by noise, the same for the whole lot.
    fn height(&self, city: &CityGrid, noise: &Noise, tile: GridCoord2D, lot: u32) -> u8 {
        let centre = Point::new(
            coordinate(city.width()) / 2.0,
            coordinate(city.height()) / 2.0,
        );
        let nearness =
            1.0 - Point::of_tile(tile).distance(centre) / centre.distance(Point::new(0.0, 0.0));
        let jitter = noise.perlin(f64::from(lot) * 0.618, 0.5);
        let storeys = 5.0f64.mul_add(nearness, jitter).round().clamp(0.0, 7.0);

        1 + u8::try_from(storeys_index(storeys)).unwrap_or(0)
    }
}

/// Splits lots whose frontage run touches two blocks: each 4-connected part of a lot gets
/// its own id (the first part keeps the old one), so a lot never spans a road.
fn renumber_split_runs(city: &CityGrid, lots: &mut [Option<u32>]) {
    let width = city.width();
    let mut next = lots.iter().flatten().max().copied().unwrap_or(0) + 1;
    let mut kept = crate::collections::BTreeSet::new();
    let mut done = vec![false; lots.len()];
    for start in 0..lots.len() {
        let Some(lot) = lots[start].filter(|_| !done[start]) else {
            continue;
        };

        let id = if kept.insert(lot) {
            lot
        } else {
            next += 1;
            next - 1
        };

        done[start] = true;
        let mut queue = VecDeque::from([start]);
        while let Some(at) = queue.pop_front() {
            lots[at] = Some(id);
            let tile = GridCoord2D::new(at % width, at / width);
            for neighbour in (0..SLOTS).filter_map(|slot| city.neighbour(tile, slot)) {
                let index = neighbour.y * width + neighbour.x;
                if !done[index] && lots[index] == Some(lot) {
                    done[index] = true;
                    queue.push_back(index);
                }
            }
        }
    }
}

/// Returns whether `tile` is part of a block: a building or nothing yet.
const fn is_block(tile: CityTile) -> bool {
    matches!(tile, CityTile::Building { .. } | CityTile::Empty)
}

/// Returns whether `tile` lies beside a road or sidewalk.
fn is_frontage(city: &CityGrid, tile: GridCoord2D) -> bool {
    (0..SLOTS)
        .filter_map(|slot| city.neighbour(tile, slot))
        .filter_map(|n| city.get(n))
        .any(|t| t.road().is_some() || t == CityTile::Sidewalk)
}

/// Returns whether every tile within two steps (Chebyshev) of `tile` belongs to `lot`,
/// so a courtyard there stays enclosed by the lot's building.
fn is_inner(lots: &[Option<u32>], width: usize, tile: GridCoord2D, lot: u32) -> bool {
    let height = lots.len() / width;
    (-2..=2_isize).all(|dy| {
        (-2..=2_isize).all(|dx| {
            let x = tile.x.checked_add_signed(dx).filter(|&x| x < width);
            let y = tile.y.checked_add_signed(dy).filter(|&y| y < height);
            x.zip(y)
                .is_some_and(|(x, y)| lots[y * width + x] == Some(lot))
        })
    })
}

/// Converts rounded storeys in `0..=7` to an integer.
fn storeys_index(storeys: f64) -> usize {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the value is rounded and clamped to 0..=7"
    )]
    let index = storeys as usize;

    index
}
