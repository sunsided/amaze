//! Hand-made ASCII prefabs stamped into finished dungeons, with rotations and mirrors.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use super::{DungeonGenerationStep, DungeonGenerationVisitor, DungeonGrid, TileType};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use core::fmt;
use core::str::FromStr;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

/// A hand-made piece of dungeon: a rectangle of tiles, some of them wildcards that leave
/// the dungeon as it is.
///
/// Parsed from ASCII, one line per row: `#` wall, `.` floor, `~` water, and `?` or a space
/// a wildcard. Short lines are padded with wildcards.
///
/// # Examples
///
/// ```
/// use amaze::dungeon::Prefab;
///
/// let pillars: Prefab = "#.#\n...\n#.#".parse().unwrap();
/// assert_eq!(pillars.variants().len(), 1);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Prefab {
    /// Columns, at least 1.
    width: usize,
    /// Rows, at least 1.
    height: usize,
    /// The tiles row by row; `None` is a wildcard.
    tiles: Vec<Option<TileType>>,
}

/// Why an ASCII picture is not a [`Prefab`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrefabError {
    /// The picture has no tile other than wildcards.
    Empty,
    /// A character is none of `#`, `.`, `~`, `?` and space.
    Tile(char),
}

impl fmt::Display for PrefabError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "a prefab needs at least one tile that is not a wildcard"),
            Self::Tile(c) => write!(
                f,
                "unexpected {c:?} in prefab, expected one of # . ~ ? or space"
            ),
        }
    }
}

impl core::error::Error for PrefabError {}

impl FromStr for Prefab {
    type Err = PrefabError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let rows: Vec<&str> = s.lines().collect();
        let width = rows
            .iter()
            .map(|row| row.chars().count())
            .max()
            .unwrap_or(0);
        let mut tiles = Vec::with_capacity(width * rows.len());
        for row in &rows {
            for c in row.chars() {
                tiles.push(match c {
                    '#' => Some(TileType::Wall),
                    '.' => Some(TileType::Floor),
                    '~' => Some(TileType::Water),
                    '?' | ' ' => None,
                    other => return Err(PrefabError::Tile(other)),
                });
            }

            tiles.extend(core::iter::repeat_n(None, width - row.chars().count()));
        }

        if tiles.iter().all(Option::is_none) {
            return Err(PrefabError::Empty);
        }

        Ok(Self {
            width,
            height: rows.len(),
            tiles,
        })
    }
}

impl Prefab {
    /// Returns the number of columns.
    #[must_use]
    pub const fn width(&self) -> usize {
        self.width
    }

    /// Returns the number of rows.
    #[must_use]
    pub const fn height(&self) -> usize {
        self.height
    }

    /// Returns the tile at column `x`, row `y`; `None` for a wildcard or outside.
    #[must_use]
    pub fn tile(&self, x: usize, y: usize) -> Option<TileType> {
        (x < self.width && y < self.height)
            .then(|| self.tiles[y * self.width + x])
            .flatten()
    }

    /// Returns the prefab turned a quarter clockwise.
    #[must_use]
    pub fn rotated(&self) -> Self {
        let tiles = (0..self.width)
            .flat_map(|x| (0..self.height).rev().map(move |y| (x, y)))
            .map(|(x, y)| self.tiles[y * self.width + x])
            .collect();

        Self {
            width: self.height,
            height: self.width,
            tiles,
        }
    }

    /// Returns the prefab mirrored left to right.
    #[must_use]
    pub fn mirrored(&self) -> Self {
        let tiles = (0..self.height)
            .flat_map(|y| (0..self.width).rev().map(move |x| (x, y)))
            .map(|(x, y)| self.tiles[y * self.width + x])
            .collect();

        Self {
            tiles,
            ..self.clone()
        }
    }

    /// Returns the distinct rotations and mirror images, at most 8, starting with `self`.
    #[must_use]
    pub fn variants(&self) -> Vec<Self> {
        let mut variants: Vec<Self> = Vec::with_capacity(8);
        let mut turned = self.clone();
        for _ in 0..4 {
            for variant in [turned.clone(), turned.mirrored()] {
                if !variants.contains(&variant) {
                    variants.push(variant);
                }
            }

            turned = turned.rotated();
        }

        variants
    }

    /// Returns whether the prefab fits with its top-left corner at `at`: inside the
    /// dungeon, and every tile that is not a wildcard on a floor that is not the exit.
    #[must_use]
    pub fn fits(&self, dungeon: &DungeonGrid, at: GridCoord2D) -> bool {
        let inside = at.x <= dungeon.width().saturating_sub(self.width)
            && at.y <= dungeon.height().saturating_sub(self.height)
            && self.width <= dungeon.width()
            && self.height <= dungeon.height();

        inside
            && self.placed(at).all(|(coord, _)| {
                dungeon.get(coord) == Some(TileType::Floor) && dungeon.exit() != Some(coord)
            })
    }

    /// Returns the map tiles the prefab's non-wildcard tiles cover at `at`, with their tile.
    fn placed(&self, at: GridCoord2D) -> impl Iterator<Item = (GridCoord2D, TileType)> + '_ {
        (0..self.height).flat_map(move |y| {
            (0..self.width).filter_map(move |x| {
                let tile = self.tiles[y * self.width + x]?;
                Some((GridCoord2D::new(at.x + x, at.y + y), tile))
            })
        })
    }
}

/// Decorates a finished dungeon with up to `count` prefabs: each round picks a random
/// fitting spot for a random variant of a random prefab and stamps it, unless that would
/// split the floor apart. Reports each changed tile and returns how many prefabs were
/// stamped; always the same for the same seed.
///
/// # Examples
///
/// ```
/// use amaze::dungeon::{BspDungeon, Prefab, decorate};
///
/// let mut dungeon = BspDungeon::new(1).generate(60, 40);
/// let pool: Prefab = "~~\n~~".parse().unwrap();
/// let stamped = decorate(&mut dungeon, &[pool], 3, 7, &mut ());
/// assert!(stamped <= 3);
/// ```
pub fn decorate<V: DungeonGenerationVisitor>(
    dungeon: &mut DungeonGrid,
    prefabs: &[Prefab],
    count: usize,
    seed: u64,
    visitor: &mut V,
) -> usize {
    let mut rng = StdRng::seed_from_u64(seed);
    let variants: Vec<Prefab> = prefabs.iter().flat_map(Prefab::variants).collect();
    let mut stamped = 0;
    for _ in 0..count.saturating_mul(4) {
        if stamped == count || variants.is_empty() {
            break;
        }

        let prefab = &variants[rng.random_range(0..variants.len())];
        let spots = fitting_spots(dungeon, prefab);
        if spots.is_empty() {
            continue;
        }

        let at = spots[rng.random_range(0..spots.len())];
        if stamp_connected(dungeon, prefab, at, visitor) {
            stamped += 1;
        }
    }

    stamped
}

/// Returns every top-left corner where `prefab` fits, row by row.
fn fitting_spots(dungeon: &DungeonGrid, prefab: &Prefab) -> Vec<GridCoord2D> {
    let (width, height) = (dungeon.width(), dungeon.height());
    if prefab.width > width || prefab.height > height {
        return Vec::new();
    }

    (0..=height - prefab.height)
        .flat_map(|y| (0..=width - prefab.width).map(move |x| GridCoord2D::new(x, y)))
        .filter(|&at| prefab.fits(dungeon, at))
        .collect()
}

/// Stamps `prefab` at `at` and reports the changed tiles, or undoes it and returns `false`
/// when the floors would no longer all reach each other.
fn stamp_connected<V: DungeonGenerationVisitor>(
    dungeon: &mut DungeonGrid,
    prefab: &Prefab,
    at: GridCoord2D,
    visitor: &mut V,
) -> bool {
    let changed: Vec<(GridCoord2D, TileType)> = prefab
        .placed(at)
        .filter(|&(_, tile)| tile != TileType::Floor)
        .collect();
    for &(coord, tile) in &changed {
        dungeon.set(coord, tile);
    }

    let anchor = dungeon
        .exit()
        .filter(|&exit| dungeon.get(exit) == Some(TileType::Floor));
    let anchor = anchor.or_else(|| dungeon.floor_iter().min_by_key(|c| (c.y, c.x)));
    let connected = anchor
        .is_some_and(|anchor| dungeon.reachable_floors(anchor).len() == dungeon.floor_count());
    if !connected {
        for &(coord, _) in &changed {
            dungeon.set(coord, TileType::Floor);
        }
        return false;
    }

    for (coord, tile) in changed {
        visitor.on_step(&match tile {
            TileType::Water => DungeonGenerationStep::PlaceWater { coord },
            _ => DungeonGenerationStep::PlaceWall { coord },
        });
    }

    true
}
