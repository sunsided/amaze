//! Structural statistics of a maze: cell degrees and path lengths.

use crate::prelude_alloc::*;
mod range;
mod texture;

pub use range::ExpressiveRange;
pub use texture::Texture;

use crate::grid_coord_2d::GridCoord2D;
use crate::hex_coord::HexCoord;
use crate::wall_cell::WallCell;
use crate::wall4_grid::Wall4Grid;
use crate::wall6_grid::Wall6Grid;

/// Counts of cell kinds and path lengths of one maze.
#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MazeStats {
    /// The number of cells with at most one open side; isolated cells count too.
    pub dead_ends: usize,
    /// The number of cells with exactly two open sides.
    pub corridors: usize,
    /// The number of cells with three or more open sides.
    pub junctions: usize,
    /// The maze diameter: the longest shortest-path distance in steps, found by two
    /// sweeps from the origin cell.
    pub longest_path: usize,
    /// The mean shortest-path distance in steps over all pairs of connected cells.
    ///
    /// This is `0.0` if no two cells connect.
    pub average_path_length: f64,
}

impl MazeStats {
    /// Measures a square-cell maze.
    ///
    /// The average path length runs a search from every cell, so the cost grows
    /// with the square of the cell count.
    #[must_use]
    pub fn from_grid(grid: &Wall4Grid) -> Self {
        Self::of::<GridCoord2D>(grid)
    }

    /// Measures a hexagonal maze.
    ///
    /// The cost grows with the square of the cell count, as for [`Self::from_grid`].
    #[must_use]
    pub fn from_grid_hex(grid: &Wall6Grid) -> Self {
        Self::of::<HexCoord>(grid)
    }

    /// Counts the cells of `grid` by their open sides and measures its paths.
    fn of<C: WallCell>(grid: &C::Grid) -> Self {
        let mut dead_ends = 0usize;
        let mut corridors = 0usize;
        let mut junctions = 0usize;

        for cell in C::cells(grid) {
            let degree = C::open_neighbors(grid, cell).count();
            match degree {
                0 | 1 => dead_ends += 1,
                2 => corridors += 1,
                _ => junctions += 1,
            }
        }

        Self {
            dead_ends,
            corridors,
            junctions,
            longest_path: maze_diameter::<C>(grid),
            average_path_length: average_shortest_path_length::<C>(grid),
        }
    }
}

/// The longest passage distance found by two sweeps from the origin cell.
fn maze_diameter<C: WallCell>(grid: &C::Grid) -> usize {
    let (width, height) = C::size(grid);
    if width == 0 || height == 0 {
        return 0;
    }

    let first = farthest_from::<C>(grid, C::origin()).0;
    farthest_from::<C>(grid, first).1
}

/// The cell farthest from `start` along the passages, with its distance.
fn farthest_from<C: WallCell>(grid: &C::Grid, start: C) -> (C, usize) {
    let (width, height) = C::size(grid);
    let dist = C::distances(grid, start);
    let mut farthest = (start, 0usize);

    for cell in C::cells(grid) {
        if let Some(d) = dist[cell.index(width, height)] {
            if d > farthest.1 {
                farthest = (cell, d);
            }
        }
    }

    farthest
}

/// The mean passage distance over every pair of connected cells.
#[expect(
    clippy::cast_precision_loss,
    reason = "distance sums and pair counts stay far below 2^52"
)]
fn average_shortest_path_length<C: WallCell>(grid: &C::Grid) -> f64 {
    let (width, height) = C::size(grid);
    if width == 0 || height == 0 {
        return 0.0;
    }

    let cells: Vec<C> = C::cells(grid).collect();
    let mut sum = 0usize;
    let mut count = 0usize;

    for (i, start) in cells.iter().copied().enumerate() {
        let dist = C::distances(grid, start);
        for end in cells.iter().copied().skip(i + 1) {
            if let Some(d) = dist[end.index(width, height)] {
                sum += d;
                count += 1;
            }
        }
    }

    if count == 0 {
        0.0
    } else {
        sum as f64 / count as f64
    }
}
