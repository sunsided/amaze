//! Plane geometry for road segments and streamlines.

use crate::grid_coord_2d::GridCoord2D;
#[cfg(not(feature = "std"))]
use num_traits::Float;

/// A point in tile units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Point {
    /// Horizontal position.
    pub x: f64,
    /// Vertical position, growing southwards.
    pub y: f64,
}

impl Point {
    /// Creates a point.
    pub(super) const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Returns the point `length` away in direction `angle` (radians, 0 pointing east).
    pub(super) fn towards(self, angle: f64, length: f64) -> Self {
        Self::new(
            length.mul_add(angle.cos(), self.x),
            length.mul_add(angle.sin(), self.y),
        )
    }

    /// Returns the distance to `other`.
    pub(super) fn distance(self, other: Self) -> f64 {
        (self.x - other.x).hypot(self.y - other.y)
    }

    /// Returns the nearest tile, or `None` when that lies outside `width` × `height`.
    pub(super) fn tile(self, width: usize, height: usize) -> Option<GridCoord2D> {
        let (x, y) = (self.x.round(), self.y.round());
        let inside = x >= 0.0 && y >= 0.0 && x < coordinate(width) && y < coordinate(height);

        inside.then(|| GridCoord2D::new(to_index(x), to_index(y)))
    }

    /// Returns the centre of `tile`.
    pub(super) fn of_tile(tile: GridCoord2D) -> Self {
        Self::new(coordinate(tile.x), coordinate(tile.y))
    }
}

/// A straight road piece.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Segment {
    /// Where the segment starts; on an existing road, except for the first two.
    pub a: Point,
    /// Where the segment ends.
    pub b: Point,
    /// Whether this is a highway rather than a street.
    pub highway: bool,
}

impl Segment {
    /// Returns the segment's direction in radians.
    pub(super) fn angle(&self) -> f64 {
        (self.b.y - self.a.y).atan2(self.b.x - self.a.x)
    }

    /// Returns the segment's length.
    pub(super) fn length(&self) -> f64 {
        self.a.distance(self.b)
    }

    /// Returns where along `self` (0 at `a`, 1 at `b`) it properly crosses `other`, if it
    /// does; touching at the ends counts too.
    pub(super) fn crossing(&self, other: &Self) -> Option<f64> {
        let (rx, ry) = (self.b.x - self.a.x, self.b.y - self.a.y);
        let (sx, sy) = (other.b.x - other.a.x, other.b.y - other.a.y);
        let denominator = rx.mul_add(sy, -(ry * sx));
        if denominator.abs() < 1e-12 {
            return None;
        }

        let (qx, qy) = (other.a.x - self.a.x, other.a.y - self.a.y);
        let t = qx.mul_add(sy, -(qy * sx)) / denominator;
        let u = qx.mul_add(ry, -(qy * rx)) / denominator;

        ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some(t)
    }
}

/// Converts a tile index to a coordinate.
pub(super) fn coordinate(value: usize) -> f64 {
    #[expect(clippy::cast_precision_loss, reason = "map sizes are far below 2^52")]
    let value = value as f64;

    value
}

/// Converts a rounded, non-negative coordinate to a tile index.
fn to_index(value: f64) -> usize {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "callers pass rounded values inside the map"
    )]
    let index = value as usize;

    index
}
