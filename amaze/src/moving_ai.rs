//! The [Moving AI benchmark formats](https://movingai.com/benchmarks/formats.html):
//! `.map` grids and `.scen` scenario lists, so any generated map can serve as a
//! pathfinding or multi-agent pathfinding benchmark.
//!
//! # Examples
//!
//! ```
//! use amaze::dungeon::BspDungeon;
//! use amaze::moving_ai::{MovingAiMap, Scenario};
//!
//! let dungeon = BspDungeon::new(3).generate(40, 30);
//! let map = MovingAiMap::from(&dungeon);
//! let text = map.to_string();
//! assert!(text.starts_with("type octile\nheight 30\nwidth 40\nmap\n"));
//! assert_eq!(MovingAiMap::parse(&text), Ok(map.clone()));
//!
//! let scenarios = map.scenarios("bsp.map", 10, 7);
//! assert_eq!(Scenario::parse_all(&Scenario::write_all(&scenarios)), Ok(scenarios));
//! ```

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

mod scenario;

pub use scenario::Scenario;

use crate::city::CityGrid;
use crate::dungeon::DungeonGrid;
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
#[cfg(feature = "representations")]
use crate::representations::PassabilityGrid;
use core::fmt;

/// Why a `.map` or `.scen` text could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MovingAiError {
    /// The header is missing or malformed: `type octile`, `height H`, `width W`, `map`.
    Header,
    /// The grid does not have `height` rows of `width` characters.
    Shape,
    /// The given line of a `.scen` file is not a valid scenario; lines count from 1.
    Scenario(usize),
}

impl fmt::Display for MovingAiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Header => write!(f, "the map header is malformed"),
            Self::Shape => write!(f, "the map rows do not match its width and height"),
            Self::Scenario(line) => write!(f, "line {line} is not a valid scenario"),
        }
    }
}

impl core::error::Error for MovingAiError {}

/// A Moving AI `.map` grid: `.` and `G` are passable ground, `S` is passable swamp, and
/// everything else (`@`, `O`, `T`, `W`) blocks movement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovingAiMap {
    /// Width in tiles.
    width: usize,
    /// Height in tiles.
    height: usize,
    /// The terrain characters, row by row; `width × height` long and all ASCII.
    tiles: Vec<u8>,
}

impl MovingAiMap {
    /// Creates a map `width` × `height` tiles large, with `.` where `passable(x, y)` holds
    /// and `@` elsewhere.
    pub fn from_fn(width: usize, height: usize, passable: impl Fn(usize, usize) -> bool) -> Self {
        let tiles = (0..width * height)
            .map(|i| {
                if passable(i % width, i / width) {
                    b'.'
                } else {
                    b'@'
                }
            })
            .collect();

        Self {
            width,
            height,
            tiles,
        }
    }

    /// Reads a map in the `.map` format. Line endings may be `\n` or `\r\n`.
    ///
    /// # Errors
    ///
    /// [`MovingAiError::Header`] when the four header lines are missing, out of order or
    /// malformed, or the type is not `octile`, and
    /// [`MovingAiError::Shape`] when the grid does not match the size or holds non-ASCII
    /// characters.
    pub fn parse(text: &str) -> Result<Self, MovingAiError> {
        let mut lines = text.lines().map(str::trim_end);
        let mut field = |key: &str| {
            let line = lines.next().ok_or(MovingAiError::Header)?;
            let (name, value) = line.split_once(char::is_whitespace).unwrap_or((line, ""));

            if name == key {
                Ok(value.trim())
            } else {
                Err(MovingAiError::Header)
            }
        };

        if field("type")? != "octile" {
            return Err(MovingAiError::Header);
        }

        let height = field("height")?
            .parse()
            .map_err(|_| MovingAiError::Header)?;
        let width = field("width")?.parse().map_err(|_| MovingAiError::Header)?;
        if !field("map")?.is_empty() {
            return Err(MovingAiError::Header);
        }

        let rows: Vec<&str> = lines.take_while(|line| !line.is_empty()).collect();
        let well_formed =
            rows.len() == height && rows.iter().all(|row| row.len() == width && row.is_ascii());
        if !well_formed {
            return Err(MovingAiError::Shape);
        }

        Ok(Self {
            width,
            height,
            tiles: rows.concat().into_bytes(),
        })
    }

    /// Returns the width in tiles.
    #[must_use]
    pub const fn width(&self) -> usize {
        self.width
    }

    /// Returns the height in tiles.
    #[must_use]
    pub const fn height(&self) -> usize {
        self.height
    }

    /// Returns whether an agent may stand on `(x, y)`; `false` outside the map.
    #[must_use]
    pub fn is_passable(&self, x: usize, y: usize) -> bool {
        x < self.width
            && y < self.height
            && matches!(self.tiles[y * self.width + x], b'.' | b'G' | b'S')
    }
}

impl fmt::Display for MovingAiMap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "type octile\nheight {}\nwidth {}\nmap",
            self.height, self.width
        )?;
        for row in self.tiles.chunks(self.width.max(1)) {
            writeln!(f, "{}", String::from_utf8_lossy(row))?;
        }

        Ok(())
    }
}

impl From<&DungeonGrid> for MovingAiMap {
    /// Floor is passable; walls and empty space are not.
    fn from(dungeon: &DungeonGrid) -> Self {
        Self::from_fn(dungeon.width(), dungeon.height(), |x, y| {
            dungeon.is_floor(GridCoord2D::new(x, y))
        })
    }
}

impl From<&CityGrid> for MovingAiMap {
    /// Walkable tiles are passable, water becomes `W` and everything else `@`, as in
    /// [`CityGrid::to_moving_ai`].
    fn from(city: &CityGrid) -> Self {
        Self::parse(&city.to_moving_ai()).expect("CityGrid writes valid maps")
    }
}

#[cfg(feature = "representations")]
impl From<&PassabilityGrid> for MovingAiMap {
    /// Passable cells are passable. Convert a square maze with
    /// `PassabilityGrid::from(&grid)` first; it gives each wall a tile of its own.
    fn from(grid: &PassabilityGrid) -> Self {
        Self::from_fn(grid.width, grid.height, |x, y| grid.is_passable(x, y))
    }
}
