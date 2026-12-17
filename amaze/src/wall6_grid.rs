//! The hexagonal maze grid: each cell stores which of its six walls are open.

use crate::collections::VecDeque;
use crate::direction6::Direction6;
use crate::hex_coord::HexCoord;
use crate::prelude_alloc::*;
use core::ops::{Index, IndexMut};

/// Encodes the walls of a six-sided cell.
pub type Wall6 = Direction6;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(try_from = "RawWall6Grid")
)]
/// A hexagonal maze as a grid of cells, each with up to six walls.
///
/// Cells use axial [`HexCoord`]s: `q` in `0..width` and `r` in `0..height`. A new grid has
/// every wall closed; generators open passages with [`Wall6Grid::remove_wall_between`].
/// The walls of two neighbours always agree.
pub struct Wall6Grid {
    /// The number of cells along the `q` axis.
    width: usize,
    /// The number of cells along the `r` axis.
    height: usize,
    /// The walls of each cell, row by row. Always `width × height` entries.
    walls: Vec<Wall6>,
}

/// A [`Wall6Grid`] as read by serde, before its wall count is checked.
#[cfg(feature = "serde")]
#[derive(serde::Deserialize)]
struct RawWall6Grid {
    /// The width in cells.
    width: usize,
    /// The height in cells.
    height: usize,
    /// The walls of each cell, row by row.
    walls: Vec<Wall6>,
}

#[cfg(feature = "serde")]
impl TryFrom<RawWall6Grid> for Wall6Grid {
    type Error = &'static str;

    fn try_from(raw: RawWall6Grid) -> Result<Self, Self::Error> {
        Self::from_walls(raw.width, raw.height, raw.walls)
            .ok_or("the wall count does not match width × height")
    }
}

impl Wall6Grid {
    /// Creates a grid of `width` × `height` cells with every wall closed.
    ///
    /// # Panics
    ///
    /// Panics if `width × height` overflows `usize`.
    #[must_use]
    pub fn new(width: usize, height: usize) -> Self {
        let cells = width.checked_mul(height).expect("the grid size overflows");
        Self {
            width,
            height,
            walls: vec![Wall6::ALL; cells],
        }
    }

    /// Builds a grid from its walls, row by row, or `None` when there are not
    /// `width × height` of them.
    #[cfg(any(feature = "serde", feature = "binary-format", feature = "json-format"))]
    pub(crate) fn from_walls(width: usize, height: usize, walls: Vec<Wall6>) -> Option<Self> {
        (width.checked_mul(height) == Some(walls.len())).then_some(Self {
            width,
            height,
            walls,
        })
    }

    /// Returns the walls of the cell at `coord`, or `None` if `coord` is outside the grid.
    #[must_use]
    pub fn get(&self, coord: HexCoord) -> Option<&Wall6> {
        if !self.contains(coord) {
            return None;
        }
        Some(&self[coord])
    }

    /// Returns the walls of the cell at `coord` for change, or `None` if `coord` is outside
    /// the grid.
    ///
    /// A change here does not update the neighbour, so the walls of two neighbours can stop
    /// to agree.
    pub fn get_mut(&mut self, coord: HexCoord) -> Option<&mut Wall6> {
        if !self.contains(coord) {
            return None;
        }
        Some(&mut self[coord])
    }

    /// Opens the passage between the neighbours `a` and `b`, on both sides.
    ///
    /// # Panics
    ///
    /// Panics if `a` and `b` are not hex neighbours, or if one of them is outside the grid.
    pub fn remove_wall_between(&mut self, a: HexCoord, b: HexCoord) {
        let dq = b.q - a.q;
        let dr = b.r - a.r;
        let dir = Direction6::from_delta(dq, dr).expect("Cells must be adjacent hex neighbors");
        let opposite = dir.opposite();

        let a_idx = self.linearize_coord(a);
        let b_idx = self.linearize_coord(b);

        self.walls[a_idx] -= dir;
        self.walls[b_idx] -= opposite;
    }

    /// Returns the number of cells along the `q` axis.
    #[must_use]
    pub fn width(&self) -> usize {
        self.width
    }

    /// Returns the number of cells along the `r` axis.
    #[must_use]
    pub fn height(&self) -> usize {
        self.height
    }

    /// Returns every cell coordinate of the grid, row by row.
    pub fn coords(&self) -> impl Iterator<Item = HexCoord> + '_ {
        (0..self.height)
            .flat_map(move |r| (0..self.width).map(move |q| HexCoord::new(axial(q), axial(r))))
    }

    /// Returns the neighbours of `cell` that lie in the grid, walls or not.
    pub fn neighbors(&self, cell: HexCoord) -> impl Iterator<Item = HexCoord> + '_ {
        let mut out = [None, None, None, None, None, None];
        let mut n = 0;

        for &dir in &Direction6::CARDINALS {
            if let Some(neighbor) = cell.try_neighbor(dir, self.width, self.height) {
                out[n] = Some(neighbor);
                n += 1;
            }
        }

        out.into_iter().flatten()
    }

    /// Returns the neighbours of `cell` that no wall separates from it.
    ///
    /// Returns nothing if `cell` is outside the grid.
    pub fn open_neighbors(&self, cell: HexCoord) -> impl Iterator<Item = HexCoord> + '_ {
        let mut out = [None, None, None, None, None, None];
        let mut n = 0;

        if let Some(walls) = self.get(cell) {
            let dirs = *walls;
            for &dir in &Direction6::CARDINALS {
                if !dirs.contains(dir) {
                    if let Some(neighbor) = cell.try_neighbor(dir, self.width, self.height) {
                        out[n] = Some(neighbor);
                        n += 1;
                    }
                }
            }
        }

        out.into_iter().flatten()
    }

    /// Computes the statistics of this maze.
    #[must_use]
    pub fn stats(&self) -> crate::stats::MazeStats {
        crate::stats::MazeStats::from_grid_hex(self)
    }

    /// Returns the passage distance from `start` to every cell, row by row.
    ///
    /// A cell that no passage connects to `start` gets `None`. If `start` is outside the
    /// grid, every cell gets `None`.
    pub(crate) fn bfs_distances(&self, start: HexCoord) -> Vec<Option<usize>> {
        let mut dist = vec![None; self.width * self.height];
        if self.get(start).is_none() {
            return dist;
        }

        let mut q = VecDeque::new();
        dist[self.linearize_coord(start)] = Some(0);
        q.push_back(start);

        while let Some(cell) = q.pop_front() {
            let base = dist[self.linearize_coord(cell)].unwrap_or(0);
            for n in self.open_neighbors(cell) {
                let idx = self.linearize_coord(n);
                if dist[idx].is_none() {
                    dist[idx] = Some(base + 1);
                    q.push_back(n);
                }
            }
        }

        dist
    }

    /// Returns `true` if `coord` lies in the grid.
    fn contains(&self, coord: HexCoord) -> bool {
        usize::try_from(coord.q).is_ok_and(|q| q < self.width)
            && usize::try_from(coord.r).is_ok_and(|r| r < self.height)
    }

    /// Returns the row-major index of `coord` in [`Wall6Grid::walls`].
    ///
    /// Panics if `coord` has a negative component. Other coordinates outside the grid fail
    /// a debug assertion.
    #[inline]
    fn linearize_coord(&self, coord: HexCoord) -> usize {
        let q = usize::try_from(coord.q).expect("HexCoord out of bounds");
        let r = usize::try_from(coord.r).expect("HexCoord out of bounds");
        debug_assert!(q < self.width && r < self.height, "HexCoord out of bounds");
        r * self.width + q
    }
}

/// Converts a column or row number of a grid to an axial coordinate component.
///
/// The cells of a grid live in one allocation, so no column or row number exceeds
/// `isize::MAX`.
fn axial(value: usize) -> isize {
    isize::try_from(value).expect("a grid has fewer than isize::MAX columns and rows")
}

impl Index<HexCoord> for Wall6Grid {
    type Output = Wall6;

    fn index(&self, index: HexCoord) -> &Self::Output {
        let index = self.linearize_coord(index);
        &self.walls[index]
    }
}

impl IndexMut<HexCoord> for Wall6Grid {
    fn index_mut(&mut self, index: HexCoord) -> &mut Self::Output {
        let index = self.linearize_coord(index);
        &mut self.walls[index]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_grid_has_all_walls() {
        let grid = Wall6Grid::new(3, 3);
        for coord in grid.coords() {
            assert!(grid[coord].is_all());
        }
    }

    #[test]
    fn remove_wall_between_works() {
        let mut grid = Wall6Grid::new(3, 3);
        let a = HexCoord::new(1, 1);
        let b = HexCoord::new(2, 1); // east of a
        grid.remove_wall_between(a, b);
        assert!(!grid[a].contains(Direction6::EAST));
        assert!(!grid[b].contains(Direction6::WEST));
    }

    #[test]
    fn neighbors_stays_in_bounds() {
        let grid = Wall6Grid::new(3, 3);
        let corner = HexCoord::new(0, 0);
        let neighbors: Vec<_> = grid.neighbors(corner).collect();
        for n in &neighbors {
            assert!(n.q >= 0 && n.q < 3 && n.r >= 0 && n.r < 3);
        }
        assert_eq!(neighbors.len(), 2); // corner has 2 neighbors in bounded axial region
    }

    #[test]
    fn open_neighbors_empty_when_all_walls() {
        let grid = Wall6Grid::new(3, 3);
        let center = HexCoord::new(1, 1);
        let open: Vec<_> = grid.open_neighbors(center).collect();
        assert_eq!(open, Vec::<HexCoord>::new());
    }

    #[test]
    fn open_neighbors_returns_passages() {
        let mut grid = Wall6Grid::new(3, 3);
        let center = HexCoord::new(1, 1);
        let east = HexCoord::new(2, 1);
        grid.remove_wall_between(center, east);
        let open: Vec<_> = grid.open_neighbors(center).collect();
        assert_eq!(open.len(), 1);
        assert_eq!(open[0], east);
    }

    #[test]
    fn bfs_distances_from_center() {
        let mut grid = Wall6Grid::new(3, 3);
        let center = HexCoord::new(1, 1);
        let neighbors: Vec<_> = grid.neighbors(center).collect();
        for n in neighbors {
            grid.remove_wall_between(center, n);
        }
        let dists = grid.bfs_distances(center);
        let center_idx = grid.linearize_coord(center);
        assert_eq!(dists[center_idx], Some(0));
    }

    #[test]
    fn get_out_of_bounds_returns_none() {
        let grid = Wall6Grid::new(3, 3);
        assert!(grid.get(HexCoord::new(-1, 0)).is_none());
        assert!(grid.get(HexCoord::new(3, 0)).is_none());
        assert!(grid.get(HexCoord::new(0, -1)).is_none());
        assert!(grid.get(HexCoord::new(0, 3)).is_none());
    }
}
