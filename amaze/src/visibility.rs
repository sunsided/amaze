//! Line of sight on dungeon tiles: symmetric shadowcasting and isovist metrics.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use crate::dungeon::{DungeonGrid, TileType};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};

/// Returns, row by row, which tiles are visible from `origin` by symmetric shadowcasting
/// (Albert Ford): floor tiles are seen when the line from `origin`'s centre to theirs
/// stays clear, so a tile sees another exactly when the other sees it, and walls are seen
/// when any part of them is. With a `radius`, only tiles within that Euclidean distance
/// count. Only walls, solid rock and the area off the map block sight; an `origin` off
/// the map sees nothing.
///
/// # Examples
///
/// ```
/// use amaze::dungeon::{DungeonGrid, TileType};
/// use amaze::preamble::GridCoord2D;
/// use amaze::visibility::field_of_view;
///
/// let mut dungeon = DungeonGrid::new(5, 5);
/// for y in 1..4 {
///     for x in 1..4 {
///         dungeon.set(GridCoord2D::new(x, y), TileType::Floor);
///     }
/// }
///
/// // An open room sees all of itself and its walls.
/// assert!(field_of_view(&dungeon, GridCoord2D::new(2, 2), None).iter().all(|&seen| seen));
/// ```
#[must_use]
pub fn field_of_view(
    dungeon: &DungeonGrid,
    origin: GridCoord2D,
    radius: Option<usize>,
) -> Vec<bool> {
    let (width, height) = (dungeon.width(), dungeon.height());
    let mut visible = vec![false; width * height];
    if origin.x >= width || origin.y >= height {
        return visible;
    }

    visible[origin.y * width + origin.x] = true;
    for quadrant in [
        Quadrant::North,
        Quadrant::East,
        Quadrant::South,
        Quadrant::West,
    ] {
        let caster = Caster {
            dungeon,
            origin,
            quadrant,
            radius,
        };
        caster.cast(&mut visible);
    }

    visible
}

/// How much of a dungeon each floor tile sees: its isovist, the visible floor tiles
/// counted with itself. Mériaux, Loría and Dudek (2026, arXiv 2610.19523) use such
/// visibility fields to compare and steer dungeon generators; small isovists are hide
/// spots, large ones open halls.
///
/// # Examples
///
/// ```
/// use amaze::dungeon::{BspDungeon, DungeonGenerator};
/// use amaze::visibility::Isovists;
///
/// let dungeon = BspDungeon::new(3).generate(40, 30);
/// let isovists = Isovists::measure(&dungeon, None);
/// assert!(isovists.mean() >= 1.0);
/// assert!(isovists.hide_spots(0.25).len() < dungeon.floor_count());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Isovists {
    /// Every floor tile, row by row, with the number of floor tiles it sees.
    pub sizes: Vec<(GridCoord2D, usize)>,
}

impl Isovists {
    /// Measures the isovist of every floor tile of `dungeon`, seeing as far as `radius`.
    #[must_use]
    pub fn measure(dungeon: &DungeonGrid, radius: Option<usize>) -> Self {
        let width = dungeon.width();
        let mut floors: Vec<GridCoord2D> = dungeon.floor_iter().collect();
        floors.sort_unstable_by_key(|c| (c.y, c.x));
        let sizes = floors
            .iter()
            .map(|&tile| {
                let visible = field_of_view(dungeon, tile, radius);
                let seen = floors.iter().filter(|c| visible[c.y * width + c.x]).count();
                (tile, seen)
            })
            .collect();

        Self { sizes }
    }

    /// Returns the mean isovist size, or 0 without floor.
    #[must_use]
    pub fn mean(&self) -> f64 {
        if self.sizes.is_empty() {
            return 0.0;
        }

        let total: usize = self.sizes.iter().map(|&(_, size)| size).sum();
        to_f64(total) / to_f64(self.sizes.len())
    }

    /// Returns the largest isovist size, or 0 without floor.
    #[must_use]
    pub fn max(&self) -> usize {
        self.sizes.iter().map(|&(_, size)| size).max().unwrap_or(0)
    }

    /// Returns the hide spots: floor tiles that see no more than `share` of the mean
    /// isovist, row by row.
    #[must_use]
    pub fn hide_spots(&self, share: f64) -> Vec<GridCoord2D> {
        let limit = share * self.mean();
        self.sizes
            .iter()
            .filter(|&&(_, size)| to_f64(size) <= limit)
            .map(|&(tile, _)| tile)
            .collect()
    }
}

/// Converts a count to `f64`; counts here stay far below 2^52, so this is exact.
#[expect(
    clippy::cast_precision_loss,
    reason = "tile counts stay far below 2^52"
)]
fn to_f64(count: usize) -> f64 {
    count as f64
}

/// One of the four 90° wedges a field of view is cast in.
#[derive(Debug, Clone, Copy)]
enum Quadrant {
    /// Up from the origin.
    North,
    /// Right of the origin.
    East,
    /// Down from the origin.
    South,
    /// Left of the origin.
    West,
}

/// A slope `num / den` with a positive `den`, kept exact.
#[derive(Debug, Clone, Copy)]
struct Slope {
    /// Numerator.
    num: i64,
    /// Denominator, positive.
    den: i64,
}

/// One row of a quadrant: the tiles `depth` steps from the origin between two slopes.
#[derive(Debug, Clone, Copy)]
struct Row {
    /// Distance from the origin along the quadrant's axis, at least 1.
    depth: i64,
    /// Slope of the row's start.
    start: Slope,
    /// Slope of the row's end.
    end: Slope,
}

impl Row {
    /// Returns the first column of the row: `depth × start`, ties rounded up.
    const fn min_col(&self) -> i64 {
        (2 * self.depth * self.start.num + self.start.den).div_euclid(2 * self.start.den)
    }

    /// Returns the last column of the row: `depth × end`, ties rounded down.
    const fn max_col(&self) -> i64 {
        -(self.end.den - 2 * self.depth * self.end.num).div_euclid(2 * self.end.den)
    }

    /// Returns whether the floor tile at `col` is seen from the origin's centre: its centre
    /// lies within the row's slopes.
    const fn is_symmetric(&self, col: i64) -> bool {
        col * self.start.den >= self.depth * self.start.num
            && col * self.end.den <= self.depth * self.end.num
    }
}

/// Returns the slope of the left edge of the tile at `depth`, `col`.
const fn edge_slope(depth: i64, col: i64) -> Slope {
    Slope {
        num: 2 * col - 1,
        den: 2 * depth,
    }
}

/// Casts one quadrant of a field of view.
struct Caster<'d> {
    /// The tiles.
    dungeon: &'d DungeonGrid,
    /// The tile seen from.
    origin: GridCoord2D,
    /// The wedge cast in.
    quadrant: Quadrant,
    /// The farthest distance seen, if limited.
    radius: Option<usize>,
}

impl Caster<'_> {
    /// Scans the quadrant row by row, splitting rows at walls, and marks what is seen.
    fn cast(&self, visible: &mut [bool]) {
        let mut rows = vec![Row {
            depth: 1,
            start: Slope { num: -1, den: 1 },
            end: Slope { num: 1, den: 1 },
        }];
        while let Some(mut row) = rows.pop() {
            if self
                .radius
                .is_some_and(|r| row.depth > i64::try_from(r).unwrap_or(i64::MAX))
            {
                continue;
            }

            let mut previous: Option<bool> = None;
            for col in row.min_col()..=row.max_col() {
                let wall = self.is_wall(row.depth, col);
                if wall || row.is_symmetric(col) {
                    self.reveal(row.depth, col, visible);
                }

                if previous == Some(true) && !wall {
                    row.start = edge_slope(row.depth, col);
                }

                if previous == Some(false) && wall {
                    rows.push(Row {
                        depth: row.depth + 1,
                        start: row.start,
                        end: edge_slope(row.depth, col),
                    });
                }

                previous = Some(wall);
            }

            if previous == Some(false) {
                rows.push(Row {
                    depth: row.depth + 1,
                    ..row
                });
            }
        }
    }

    /// Returns the map tile at `depth`, `col` of the quadrant, or `None` off the map.
    fn tile(&self, depth: i64, col: i64) -> Option<GridCoord2D> {
        let (dx, dy) = match self.quadrant {
            Quadrant::North => (col, -depth),
            Quadrant::South => (col, depth),
            Quadrant::East => (depth, col),
            Quadrant::West => (-depth, col),
        };
        let x = self
            .origin
            .x
            .checked_add_signed(isize::try_from(dx).ok()?)?;
        let y = self
            .origin
            .y
            .checked_add_signed(isize::try_from(dy).ok()?)?;

        (x < self.dungeon.width() && y < self.dungeon.height()).then(|| GridCoord2D::new(x, y))
    }

    /// Returns whether the tile at `depth`, `col` blocks sight: walls, solid rock and the
    /// area off the map do; floor and water do not.
    fn is_wall(&self, depth: i64, col: i64) -> bool {
        self.tile(depth, col).is_none_or(|tile| {
            !matches!(
                self.dungeon.get(tile),
                Some(TileType::Floor | TileType::Water)
            )
        })
    }

    /// Marks the tile at `depth`, `col` seen, when it is on the map and within the radius.
    fn reveal(&self, depth: i64, col: i64, visible: &mut [bool]) {
        let within = self.radius.is_none_or(|r| {
            let r = i64::try_from(r).unwrap_or(i64::MAX / 4);
            depth * depth + col * col <= r * r
        });
        if let Some(tile) = self.tile(depth, col).filter(|_| within) {
            visible[tile.y * self.dungeon.width() + tile.x] = true;
        }
    }
}
