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

#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MazeStats {
    pub dead_ends: usize,
    pub corridors: usize,
    pub junctions: usize,
    pub longest_path: usize,
    pub average_path_length: f64,
}

impl MazeStats {
    pub fn from_grid(grid: &Wall4Grid) -> Self {
        Self::of::<GridCoord2D>(grid)
    }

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
