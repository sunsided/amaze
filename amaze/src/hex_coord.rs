//! Axial coordinates on a hexagonal grid.

use crate::direction6::Direction6;
use core::ops::{Add, Sub};

/// A cell position on a hexagonal grid in axial coordinates.
///
/// A grid of `width` by `height` cells holds the coordinates with
/// `0 <= q < width` and `0 <= r < height`. Values outside that range are valid
/// as intermediate results.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default, Ord, PartialOrd)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct HexCoord {
    /// The column along the q axis; it grows to the east.
    pub q: isize,
    /// The row along the r axis; it grows to the south-east.
    pub r: isize,
}

impl HexCoord {
    /// Creates a coordinate from its axial components.
    #[inline]
    #[must_use]
    pub fn new(q: isize, r: isize) -> Self {
        Self { q, r }
    }

    /// Returns this coordinate moved by `dq` along q and `dr` along r.
    #[inline]
    #[must_use]
    pub fn offset(&self, dq: isize, dr: isize) -> Self {
        Self {
            q: self.q + dq,
            r: self.r + dr,
        }
    }

    /// Returns the adjacent cell in direction `dir`.
    ///
    /// If `dir` is not a single direction, this returns the coordinate itself.
    /// The result can be outside the grid.
    #[inline]
    #[must_use]
    pub fn neighbor(&self, dir: Direction6) -> Self {
        match dir {
            Direction6::EAST => self.offset(1, 0),
            Direction6::WEST => self.offset(-1, 0),
            Direction6::NE => self.offset(1, -1),
            Direction6::NW => self.offset(0, -1),
            Direction6::SE => self.offset(0, 1),
            Direction6::SW => self.offset(-1, 1),
            _ => *self,
        }
    }

    /// Returns the adjacent cell in direction `dir` if it is inside a grid of
    /// `width` by `height` cells, otherwise `None`.
    #[inline]
    #[must_use]
    pub fn try_neighbor(&self, dir: Direction6, width: usize, height: usize) -> Option<Self> {
        let n = self.neighbor(dir);
        let q_inside = usize::try_from(n.q).is_ok_and(|q| q < width);
        let r_inside = usize::try_from(n.r).is_ok_and(|r| r < height);
        if q_inside && r_inside { Some(n) } else { None }
    }
}

impl Add<HexCoord> for HexCoord {
    type Output = Self;

    fn add(self, rhs: HexCoord) -> Self::Output {
        Self::new(self.q + rhs.q, self.r + rhs.r)
    }
}

impl Sub<HexCoord> for HexCoord {
    type Output = Self;

    fn sub(self, rhs: HexCoord) -> Self::Output {
        Self::new(self.q - rhs.q, self.r - rhs.r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_coord() {
        let c = HexCoord::new(3, 5);
        assert_eq!(c.q, 3);
        assert_eq!(c.r, 5);
    }

    #[test]
    fn offset_works() {
        let c = HexCoord::new(2, 3);
        let n = c.offset(1, -1);
        assert_eq!(n.q, 3);
        assert_eq!(n.r, 2);
    }

    #[test]
    fn neighbor_east() {
        let c = HexCoord::new(2, 3);
        let n = c.neighbor(Direction6::EAST);
        assert_eq!(n.q, 3);
        assert_eq!(n.r, 3);
    }

    #[test]
    fn neighbor_west() {
        let c = HexCoord::new(2, 3);
        let n = c.neighbor(Direction6::WEST);
        assert_eq!(n.q, 1);
        assert_eq!(n.r, 3);
    }

    #[test]
    fn neighbor_ne() {
        let c = HexCoord::new(2, 3);
        let n = c.neighbor(Direction6::NE);
        assert_eq!(n.q, 3);
        assert_eq!(n.r, 2);
    }

    #[test]
    fn neighbor_nw() {
        let c = HexCoord::new(2, 3);
        let n = c.neighbor(Direction6::NW);
        assert_eq!(n.q, 2);
        assert_eq!(n.r, 2);
    }

    #[test]
    fn neighbor_se() {
        let c = HexCoord::new(2, 3);
        let n = c.neighbor(Direction6::SE);
        assert_eq!(n.q, 2);
        assert_eq!(n.r, 4);
    }

    #[test]
    fn neighbor_sw() {
        let c = HexCoord::new(2, 3);
        let n = c.neighbor(Direction6::SW);
        assert_eq!(n.q, 1);
        assert_eq!(n.r, 4);
    }

    #[test]
    fn try_neighbor_in_bounds() {
        let c = HexCoord::new(2, 2);
        assert!(c.try_neighbor(Direction6::EAST, 5, 5).is_some());
        assert!(c.try_neighbor(Direction6::WEST, 5, 5).is_some());
    }

    #[test]
    fn try_neighbor_out_of_bounds() {
        let c = HexCoord::new(0, 0);
        assert!(c.try_neighbor(Direction6::WEST, 5, 5).is_none());
        assert!(c.try_neighbor(Direction6::NW, 5, 5).is_none());
    }

    #[test]
    fn add_works() {
        let a = HexCoord::new(1, 2);
        let b = HexCoord::new(3, 4);
        let c = a + b;
        assert_eq!(c.q, 4);
        assert_eq!(c.r, 6);
    }

    #[test]
    fn sub_works() {
        let a = HexCoord::new(5, 7);
        let b = HexCoord::new(2, 3);
        let c = a - b;
        assert_eq!(c.q, 3);
        assert_eq!(c.r, 4);
    }
}
