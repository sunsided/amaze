//! A tensor field blended from grid and radial basis fields.

use crate::city::geometry::Point;

/// One basis field: a preferred direction around a centre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Basis {
    /// Parallel streets at `angle` (radians) around `centre`.
    Grid {
        /// Where the field is strongest.
        centre: Point,
        /// Direction of the major streets.
        angle: f64,
    },
    /// Spokes and rings around `centre`.
    Radial {
        /// Centre of the spokes and rings.
        centre: Point,
    },
}

impl Basis {
    /// Returns the field's centre.
    const fn centre(&self) -> Point {
        match *self {
            Self::Grid { centre, .. } | Self::Radial { centre } => centre,
        }
    }

    /// Returns the major direction (radians) this basis prefers at `point`.
    fn angle_at(&self, point: Point) -> f64 {
        match *self {
            Self::Grid { angle, .. } => angle,
            Self::Radial { centre } => (point.y - centre.y).atan2(point.x - centre.x),
        }
    }
}

/// A sum of basis fields, each weighted by a Gaussian of the distance to its centre.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct TensorField {
    /// The basis fields.
    bases: Vec<Basis>,
    /// Distance at which a basis' weight has fallen to `1/e`.
    reach: f64,
}

impl TensorField {
    /// Creates the field of `bases`, each reaching about `reach` tiles.
    pub(super) const fn new(bases: Vec<Basis>, reach: f64) -> Self {
        Self { bases, reach }
    }

    /// Returns the unit direction of the major (`minor == false`) or minor eigenvector at
    /// `point`, or `None` where the bases cancel out.
    pub(super) fn direction(&self, point: Point, minor: bool) -> Option<(f64, f64)> {
        // A symmetric traceless tensor is (cos 2θ, sin 2θ) scaled; summing them blends the
        // directions without caring about their sign.
        let (a, b) = self.bases.iter().fold((0.0_f64, 0.0_f64), |(a, b), basis| {
            let distance = basis.centre().distance(point) / self.reach;
            let weight = (-distance * distance).exp();
            let twice = 2.0 * basis.angle_at(point);
            (
                weight.mul_add(twice.cos(), a),
                weight.mul_add(twice.sin(), b),
            )
        });

        if a.hypot(b) < 1e-9 {
            return None;
        }

        let angle = b.atan2(a) / 2.0
            + if minor {
                std::f64::consts::FRAC_PI_2
            } else {
                0.0
            };
        Some((angle.cos(), angle.sin()))
    }
}
