//! The cells of the square and hex wall grids, so the graph representations and the maze
//! statistics are written once for both grids.

use crate::grid_coord_2d::GridCoord2D;
use crate::hex_coord::HexCoord;
use crate::prelude_alloc::*;
use crate::wall4_grid::Wall4Grid;
use crate::wall6_grid::Wall6Grid;
use core::hash::Hash;

/// A cell coordinate of a wall grid: [`GridCoord2D`] of [`Wall4Grid`] or [`HexCoord`] of
/// [`Wall6Grid`].
///
/// The trait is public but unreachable from outside the crate, so no other type can
/// implement it.
pub trait WallCell: Copy + Eq + Ord + Hash {
    /// The wall grid whose cells these are.
    type Grid;

    /// The cell distances are measured from first when looking for the longest path.
    fn origin() -> Self;

    /// The width and height of `grid`, in cells.
    fn size(grid: &Self::Grid) -> (usize, usize);

    /// Every cell of `grid`, row by row.
    fn cells(grid: &Self::Grid) -> impl Iterator<Item = Self> + '_;

    /// The neighbours of `cell` that no wall separates from it.
    fn open_neighbors(grid: &Self::Grid, cell: Self) -> impl Iterator<Item = Self> + '_;

    /// The passage distance from `start` to every cell, indexed by [`WallCell::index`].
    fn distances(grid: &Self::Grid, start: Self) -> Vec<Option<usize>>;

    /// The row-major index of this cell in a grid `width` cells wide and `height` tall.
    fn index(self, width: usize, height: usize) -> usize;

    /// Whether this cell lies in a grid `width` cells wide and `height` tall.
    #[cfg(feature = "representations")]
    fn within(self, width: usize, height: usize) -> bool;

    /// The cell at row-major `index` of a grid `width` cells wide.
    #[cfg(feature = "petgraph")]
    fn from_index(index: usize, width: usize) -> Self;
}

impl WallCell for GridCoord2D {
    type Grid = Wall4Grid;

    fn origin() -> Self {
        Self::default()
    }

    fn size(grid: &Wall4Grid) -> (usize, usize) {
        (grid.width(), grid.height())
    }

    fn cells(grid: &Wall4Grid) -> impl Iterator<Item = Self> + '_ {
        grid.coords()
    }

    fn open_neighbors(grid: &Wall4Grid, cell: Self) -> impl Iterator<Item = Self> + '_ {
        grid.open_neighbors(cell)
    }

    fn distances(grid: &Wall4Grid, start: Self) -> Vec<Option<usize>> {
        grid.bfs_distances(start)
    }

    fn index(self, width: usize, height: usize) -> usize {
        let index = self.y * width + self.x;
        assert!(index < width * height, "Linear index out of bounds");
        index
    }

    #[cfg(feature = "representations")]
    fn within(self, width: usize, height: usize) -> bool {
        self.x < width && self.y < height
    }

    #[cfg(feature = "petgraph")]
    fn from_index(index: usize, width: usize) -> Self {
        Self::new(index % width, index / width)
    }
}

impl WallCell for HexCoord {
    type Grid = Wall6Grid;

    fn origin() -> Self {
        Self::new(0, 0)
    }

    fn size(grid: &Wall6Grid) -> (usize, usize) {
        (grid.width(), grid.height())
    }

    fn cells(grid: &Wall6Grid) -> impl Iterator<Item = Self> + '_ {
        grid.coords()
    }

    fn open_neighbors(grid: &Wall6Grid, cell: Self) -> impl Iterator<Item = Self> + '_ {
        grid.open_neighbors(cell)
    }

    fn distances(grid: &Wall6Grid, start: Self) -> Vec<Option<usize>> {
        grid.bfs_distances(start)
    }

    fn index(self, width: usize, _height: usize) -> usize {
        let q = usize::try_from(self.q).expect("a grid cell has no negative component");
        let r = usize::try_from(self.r).expect("a grid cell has no negative component");

        r * width + q
    }

    #[cfg(feature = "representations")]
    fn within(self, width: usize, height: usize) -> bool {
        usize::try_from(self.q).is_ok_and(|q| q < width)
            && usize::try_from(self.r).is_ok_and(|r| r < height)
    }

    #[cfg(feature = "petgraph")]
    fn from_index(index: usize, width: usize) -> Self {
        let axial = |value: usize| {
            isize::try_from(value).expect("a grid has fewer than isize::MAX columns and rows")
        };

        Self::new(axial(index % width), axial(index / width))
    }
}
