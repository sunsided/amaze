//! Small seeded coherent noise: Perlin, simplex and Worley, with fractal octaves.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use rand::SeedableRng;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;

/// The eight gradient directions shared by Perlin and simplex noise.
const GRADIENTS: [(f64, f64); 8] = [
    (1.0, 1.0),
    (-1.0, 1.0),
    (1.0, -1.0),
    (-1.0, -1.0),
    (1.0, 0.0),
    (-1.0, 0.0),
    (0.0, 1.0),
    (0.0, -1.0),
];

/// Seeded 2D noise: a shuffled permutation table drives the gradients and feature points.
///
/// # Examples
///
/// ```
/// use amaze::noise::Noise;
///
/// let noise = Noise::new(7);
/// let value = noise.perlin(1.3, 2.7);
/// assert!((-1.0..=1.0).contains(&value));
/// assert_eq!(value, Noise::new(7).perlin(1.3, 2.7));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Noise {
    /// A permutation of `0..256`, repeated once: 512 entries, so `perm[perm[i] + j]` and
    /// `perm[h + 128]` for `i, j, h < 256` need no wrap.
    perm: Vec<u8>,
}

impl Noise {
    /// Creates the noise for `seed`; the same seed always gives the same noise.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        let mut perm: Vec<u8> = (0..=255).collect();
        perm.shuffle(&mut StdRng::seed_from_u64(seed));
        perm.extend_from_within(..);

        Self { perm }
    }

    /// Returns a hash in `0..256` of the lattice point `(i, j)`.
    fn hash(&self, i: i64, j: i64) -> usize {
        let wrap = |v: i64| usize::try_from(v.rem_euclid(256)).expect("in 0..256");

        usize::from(self.perm[usize::from(self.perm[wrap(i)]) + wrap(j)])
    }

    /// Returns improved Perlin gradient noise at `(x, y)`, in about `-1..=1`; zero on
    /// lattice points.
    #[must_use]
    #[expect(
        clippy::many_single_char_names,
        reason = "the names follow the published Perlin noise formulas"
    )]
    pub fn perlin(&self, x: f64, y: f64) -> f64 {
        let (xf, yf) = (x.floor(), y.floor());
        let (i, j) = (lattice(xf), lattice(yf));
        let (dx, dy) = (x - xf, y - yf);
        let corner = |ci: i64, cj: i64, ox: f64, oy: f64| {
            let (gx, gy) = GRADIENTS[self.hash(ci, cj) % 8];
            gx * ox + gy * oy
        };

        let (u, v) = (fade(dx), fade(dy));
        let bottom = lerp(corner(i, j, dx, dy), corner(i + 1, j, dx - 1.0, dy), u);
        let top = lerp(
            corner(i, j + 1, dx, dy - 1.0),
            corner(i + 1, j + 1, dx - 1.0, dy - 1.0),
            u,
        );

        (lerp(bottom, top, v) * core::f64::consts::FRAC_1_SQRT_2 * 2.0).clamp(-1.0, 1.0)
    }

    /// Returns simplex noise at `(x, y)`, in about `-1..=1` (Gustavson's formulation).
    #[must_use]
    #[expect(
        clippy::many_single_char_names,
        reason = "the names follow Gustavson's simplex noise formulas"
    )]
    pub fn simplex(&self, x: f64, y: f64) -> f64 {
        let sqrt3 = 3.0_f64.sqrt();
        let (skew, unskew) = (0.5 * (sqrt3 - 1.0), (3.0 - sqrt3) / 6.0);
        let s = (x + y) * skew;
        let (i, j) = ((x + s).floor(), (y + s).floor());
        let t = (i + j) * unskew;
        let (x0, y0) = (x - (i - t), y - (j - t));
        let (i1, j1) = if x0 > y0 { (1.0, 0.0) } else { (0.0, 1.0) };
        let corners = [
            (0.0, 0.0, x0, y0),
            (i1, j1, x0 - i1 + unskew, y0 - j1 + unskew),
            (1.0, 1.0, x0 - 1.0 + 2.0 * unskew, y0 - 1.0 + 2.0 * unskew),
        ];

        let sum: f64 = corners
            .iter()
            .map(|&(ci, cj, cx, cy)| {
                let falloff = 0.5 - cx * cx - cy * cy;
                if falloff <= 0.0 {
                    return 0.0;
                }

                let (gx, gy) = GRADIENTS[self.hash(lattice(i + ci), lattice(j + cj)) % 8];
                falloff.powi(4) * (gx * cx + gy * cy)
            })
            .sum();

        (70.0 * sum).clamp(-1.0, 1.0)
    }

    /// Returns the distances from `(x, y)` to the nearest and second-nearest feature
    /// points of Worley (cellular) noise, one jittered point per unit cell.
    #[must_use]
    #[expect(
        clippy::many_single_char_names,
        reason = "the names follow the usual Worley noise notation"
    )]
    pub fn worley(&self, x: f64, y: f64) -> (f64, f64) {
        let (i, j) = (lattice(x.floor()), lattice(y.floor()));
        let (mut f1, mut f2) = (f64::MAX, f64::MAX);
        for cj in j - 1..=j + 1 {
            for ci in i - 1..=i + 1 {
                let h = self.hash(ci, cj);
                let jitter = |v: usize| f64::from(self.perm[v]) / 255.0;
                let (px, py) = (unlattice(ci) + jitter(h), unlattice(cj) + jitter(h + 128));
                let d = (px - x).hypot(py - y);
                if d < f1 {
                    (f1, f2) = (d, f1);
                } else if d < f2 {
                    f2 = d;
                }
            }
        }

        (f1, f2)
    }

    /// Returns `octaves` layers of `sample` summed at doubling frequencies and halving
    /// amplitudes (fractal Brownian motion), normalised back to the range of one layer.
    #[must_use]
    pub fn fractal(
        &self,
        x: f64,
        y: f64,
        octaves: usize,
        sample: impl Fn(&Self, f64, f64) -> f64,
    ) -> f64 {
        let (mut sum, mut amplitude, mut frequency, mut total) = (0.0, 1.0, 1.0, 0.0);
        for _ in 0..octaves.max(1) {
            sum += amplitude * sample(self, x * frequency, y * frequency);
            total += amplitude;
            amplitude *= 0.5;
            frequency *= 2.0;
        }

        sum / total
    }
}

/// Returns the lattice index of a floored coordinate.
fn lattice(floored: f64) -> i64 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "noise coordinates stay far below 2^63"
    )]
    let index = floored as i64;

    index
}

/// Returns a lattice index as a coordinate.
fn unlattice(index: i64) -> f64 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "lattice indices stay far below 2^52"
    )]
    let coordinate = index as f64;

    coordinate
}

/// Perlin's quintic fade curve, `6t⁵ − 15t⁴ + 10t³`.
fn fade(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// Linear interpolation from `a` to `b` by `t`.
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    (b - a).mul_add(t, a)
}
