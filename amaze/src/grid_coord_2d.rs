//! Column and row coordinates on a rectangular grid, and the traits that map them to
//! linear cell indices.

#[cfg(feature = "alloc")]
use crate::prelude_alloc::*;
use core::ops::{Add, Sub};

/// A cell position on a rectangular grid.
///
/// The origin `(0, 0)` is the top-left cell. `x` grows to the right and `y` grows
/// down.
#[derive(Debug, Default, Eq, PartialEq, Copy, Clone, Ord, PartialOrd, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GridCoord2D {
    /// The column, counted from the left edge.
    pub x: usize,
    /// The row, counted from the top edge.
    pub y: usize,
}

impl GridCoord2D {
    /// Creates a coordinate from column `x` and row `y`.
    #[inline]
    #[must_use]
    pub fn new(x: usize, y: usize) -> Self {
        Self { x, y }
    }

    /// Returns the cell one row above, or `None` in the top row.
    #[inline]
    #[must_use]
    pub fn up(&self) -> Option<Self> {
        self.y.checked_sub(1).map(|y| Self::new(self.x, y))
    }

    /// Returns the cell one row below, or `None` if the row index overflows.
    ///
    /// This does not check the grid height.
    #[inline]
    #[must_use]
    pub fn down(&self) -> Option<Self> {
        self.y.checked_add(1).map(|y| Self::new(self.x, y))
    }

    /// Returns the cell one column to the left, or `None` in the left column.
    #[inline]
    #[must_use]
    pub fn left(&self) -> Option<Self> {
        self.x.checked_sub(1).map(|x| Self::new(x, self.y))
    }

    /// Returns the cell one column to the right, or `None` if the column index overflows.
    ///
    /// This does not check the grid width.
    #[inline]
    #[must_use]
    pub fn right(&self) -> Option<Self> {
        self.x.checked_add(1).map(|x| Self::new(x, self.y))
    }
}

impl Add<GridCoord2D> for GridCoord2D {
    type Output = Self;

    fn add(self, rhs: GridCoord2D) -> Self::Output {
        Self::new(self.x + rhs.x, self.y + rhs.y)
    }
}

impl Sub<GridCoord2D> for GridCoord2D {
    type Output = Self;

    fn sub(self, rhs: GridCoord2D) -> Self::Output {
        Self::new(self.x - rhs.x, self.y - rhs.y)
    }
}

/// Maps a grid coordinate to the index of its cell in row-major order.
pub trait LinearizeCoords2D {
    /// Returns the row-major index `y * width + x` of `coords`.
    ///
    /// # Panics
    ///
    /// The blanket implementation panics if the index is not inside the grid.
    fn linearize_coords(&self, coords: GridCoord2D) -> usize;
}

/// Gives the size of a rectangular grid, in cells.
pub trait GetCoordinateBounds2D {
    /// Returns the number of columns.
    fn width(&self) -> usize;

    /// Returns the number of rows.
    fn height(&self) -> usize;
}

impl<T> LinearizeCoords2D for T
where
    T: GetCoordinateBounds2D,
{
    #[inline]
    fn linearize_coords(&self, coords: GridCoord2D) -> usize {
        let width = self.width();
        let height = self.height();

        let coords = coords.y * width + coords.x;
        assert!(coords < width * height, "Linear index out of bounds");
        coords
    }
}

/// Returns the tiles of a 4-connected line from `a` to `b`, both included: every step
/// moves along one axis, so the line never leaks through a diagonal.
#[cfg(feature = "alloc")]
pub(crate) fn line4(a: GridCoord2D, b: GridCoord2D) -> Vec<GridCoord2D> {
    let (dx, dy) = (a.x.abs_diff(b.x), a.y.abs_diff(b.y));
    let mut at = a;
    let mut tiles = vec![a];
    let (mut moved_x, mut moved_y) = (0, 0);
    while at != b {
        // Step along the axis that lags behind the ideal line.
        if moved_x * dy <= moved_y * dx && at.x != b.x {
            at.x = if b.x > at.x { at.x + 1 } else { at.x - 1 };
            moved_x += 1;
        } else {
            at.y = if b.y > at.y { at.y + 1 } else { at.y - 1 };
            moved_y += 1;
        }

        tiles.push(at);
    }

    tiles
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wall4_grid::Wall4Grid;

    #[test]
    fn linearize_coords_correctly() {
        let grid = Wall4Grid::new(4, 4); // 4x4 grid
        assert_eq!(grid.linearize_coords(GridCoord2D::new(0, 0)), 0);
        assert_eq!(grid.linearize_coords(GridCoord2D::new(1, 0)), 1);
        assert_eq!(grid.linearize_coords(GridCoord2D::new(3, 0)), 3);
        assert_eq!(grid.linearize_coords(GridCoord2D::new(0, 1)), 4);
        assert_eq!(grid.linearize_coords(GridCoord2D::new(2, 2)), 10);
        assert_eq!(grid.linearize_coords(GridCoord2D::new(3, 3)), 15);
    }

    #[test]
    #[should_panic(expected = "Linear index out of bounds")]
    fn linearize_coords_out_of_bounds_panics() {
        let grid = Wall4Grid::new(3, 3); // 3x3 grid
        // This should panic as (3, 3) is out of bounds for 0-based indexing
        grid.linearize_coords(GridCoord2D::new(3, 3));
    }
}
