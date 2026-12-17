//! Regular tilings of the hyperbolic plane, drawn in the Poincaré disk.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use super::{CellId, Point2, Topology};
use crate::collections::HashMap;
use core::f64::consts::PI;
use core::ops::{Add, Div, Mul, Neg, Sub};

/// Radius of the Poincaré disk in layout units.
const DISK_RADIUS: f64 = 10.0;

/// The regular `{p, q}` tiling of the hyperbolic plane, `p`-gons with `q` meeting at every
/// vertex, cut off after `rings` rings of cells around a central one and drawn in the
/// Poincaré disk, a circle of radius 10 centred on the origin of layout space.
///
/// Cells shrink towards the rim, and every ring holds more cells than the last, so a
/// maze on it branches the way a tree does. Each cell is the central polygon moved by an
/// orientation-preserving Möbius map; its neighbour across side `i` is that map composed
/// with the half-turn about the midpoint of the central polygon's side `i`. New cells are
/// told apart from known ones by their centre on the hyperboloid, where distances do not
/// shrink towards the rim. Sides are drawn as straight chords of the true circular arcs.
///
/// # Examples
///
/// ```
/// use amaze::generators::{MazeGenerator, Wilson};
/// use amaze::topology::{HyperbolicTopology, Topology};
///
/// let tiling = HyperbolicTopology::new(7, 3, 2);
/// assert_eq!(tiling.cell_count(), 1 + 7 + 21);
/// let maze = Wilson::new(1).generate(tiling);
/// assert_eq!(maze.topology().cells().map(|c| maze.open_neighbours(c).count()).sum::<usize>(), 2 * 28);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct HyperbolicTopology {
    /// Sides of every cell.
    p: usize,
    /// Corners of every cell, each listing one layout point per side, clockwise in y-down
    /// coordinates.
    polygons: Vec<Vec<Point2>>,
    /// Neighbour across each side of every cell; `None` past the last ring.
    neighbours: Vec<Vec<Option<CellId>>>,
    /// Ring of every cell: 0 for the centre.
    rings: Vec<usize>,
}

impl HyperbolicTopology {
    /// Builds the `{p, q}` tiling out to `rings` rings around the central cell.
    ///
    /// # Panics
    ///
    /// Panics unless `(p − 2)(q − 2) > 4`, which makes the tiling hyperbolic, `p` is at
    /// most [`MAX_SLOTS`](super::MAX_SLOTS), and the tiling stays under a million cells.
    #[must_use]
    pub fn new(p: usize, q: usize, rings: usize) -> Self {
        assert!(
            p >= 3 && q >= 3 && (p - 2) * (q - 2) > 4,
            "{{{p}, {q}}} is not hyperbolic"
        );
        assert!(p <= super::MAX_SLOTS, "cells have at most MAX_SLOTS sides");

        let central = Central::new(p, q);
        let mut builder = Builder {
            central: &central,
            transforms: vec![Mobius::IDENTITY],
            neighbours: vec![vec![None; p]],
            rings: vec![0],
            index: HashMap::from([(key(Complex::ZERO), 0)]),
        };
        builder.grow(rings);

        Self {
            p,
            polygons: builder
                .transforms
                .iter()
                .map(|t| central.polygon(t))
                .collect(),
            neighbours: builder.neighbours,
            rings: builder.rings,
        }
    }

    /// Returns the ring of `cell`: 0 for the central cell, 1 for those around it, and so on.
    #[must_use]
    pub fn ring(&self, cell: CellId) -> usize {
        self.rings[cell]
    }
}

impl Topology for HyperbolicTopology {
    fn cell_count(&self) -> usize {
        self.polygons.len()
    }

    fn slot_count(&self, _cell: CellId) -> usize {
        self.p
    }

    fn neighbour(&self, cell: CellId, slot: usize) -> Option<CellId> {
        *self.neighbours.get(cell)?.get(slot)?
    }

    fn cell_polygon(&self, cell: CellId) -> Vec<Point2> {
        self.polygons[cell].clone()
    }

    fn opposite_slot(&self, cell: CellId, slot: usize) -> Option<usize> {
        let other = self.neighbour(cell, slot)?;
        self.neighbours[other].iter().position(|&n| n == Some(cell))
    }
}

/// The central cell: its corners and side midpoints in the disk, and the half-turns that
/// carry it onto its neighbours.
struct Central {
    /// Corners in the unit disk, at increasing angles.
    corners: Vec<Complex>,
    /// Half-turn about the midpoint of each side.
    half_turns: Vec<Mobius>,
}

impl Central {
    /// Builds the central `p`-gon of the `{p, q}` tiling.
    fn new(p: usize, q: usize) -> Self {
        let (p_f, q_f) = (to_f64(p), to_f64(q));
        // Hyperbolic circumradius and inradius, then their distance in the disk model.
        let circum = ((PI / p_f).tan() * (PI / q_f).tan()).recip().acosh();
        let inner = ((PI / q_f).cos() / (PI / p_f).sin()).acosh();
        let (r_corner, r_middle) = ((circum / 2.0).tanh(), (inner / 2.0).tanh());
        let angle = |k: f64| 2.0 * PI * k / p_f;

        Self {
            corners: (0..p)
                .map(|k| Complex::polar(r_corner, angle(to_f64(k))))
                .collect(),
            half_turns: (0..p)
                .map(|k| Mobius::half_turn(Complex::polar(r_middle, angle(to_f64(k) + 0.5))))
                .collect(),
        }
    }

    /// Returns the polygon that `transform` carries the central cell onto, in layout space.
    fn polygon(&self, transform: &Mobius) -> Vec<Point2> {
        self.corners
            .iter()
            .map(|&corner| {
                let z = transform.apply(corner);
                #[expect(clippy::cast_possible_truncation, reason = "layout is in f32")]
                let point = Point2::new((z.re * DISK_RADIUS) as f32, (z.im * DISK_RADIUS) as f32);
                point
            })
            .collect()
    }
}

/// Grows the tiling ring by ring.
struct Builder<'a> {
    /// The central cell.
    central: &'a Central,
    /// The map that carries the central cell onto each cell.
    transforms: Vec<Mobius>,
    /// Neighbour across each side of every cell.
    neighbours: Vec<Vec<Option<CellId>>>,
    /// Ring of every cell.
    rings: Vec<usize>,
    /// Cell of each hyperboloid key.
    index: HashMap<(i64, i64), CellId>,
}

impl Builder<'_> {
    /// Adds rings until there are `rings` around the centre, then links the last ring's
    /// cells among themselves.
    fn grow(&mut self, rings: usize) {
        let mut frontier = vec![0];
        for ring in 1..=rings {
            let mut next = Vec::new();
            for &cell in &frontier {
                for side in 0..self.central.corners.len() {
                    if let Some(new) = self.visit(cell, side, Some(ring)) {
                        next.push(new);
                    }
                }
            }

            assert!(
                self.transforms.len() < 1_000_000,
                "the tiling grows past a million cells"
            );
            frontier = next;
        }

        for cell in frontier {
            for side in 0..self.central.corners.len() {
                self.visit(cell, side, None);
            }
        }
    }

    /// Links `cell` to its neighbour across `side`, creating the neighbour in `ring` when
    /// it is new and `ring` is given. Returns the neighbour when it was created.
    fn visit(&mut self, cell: CellId, side: usize, ring: Option<usize>) -> Option<CellId> {
        if self.neighbours[cell][side].is_some() {
            return None;
        }

        let transform = self.transforms[cell].compose(&self.central.half_turns[side]);
        let key = key(transform.apply(Complex::ZERO));
        let (other, created) = match self.index.get(&key) {
            Some(&other) => (other, false),
            None => {
                let ring = ring?;
                let other = self.transforms.len();
                self.transforms.push(transform);
                self.neighbours.push(vec![None; self.central.corners.len()]);
                self.rings.push(ring);
                self.index.insert(key, other);
                (other, true)
            }
        };

        let back = self.matching_side(cell, side, other);
        self.neighbours[cell][side] = Some(other);
        self.neighbours[other][back] = Some(cell);

        created.then_some(other)
    }

    /// Returns the side of `other` that `side` of `cell` touches: the one with the same
    /// midpoint.
    fn matching_side(&self, cell: CellId, side: usize, other: CellId) -> usize {
        let middle = |c: CellId, s: usize| {
            let half_turn = &self.central.half_turns[s];
            // The half-turn fixes its side's midpoint; the cell's map carries it along.
            self.transforms[c].apply(half_turn.fixed_point())
        };
        let target = middle(cell, side);

        (0..self.central.corners.len())
            .min_by(|&a, &b| {
                let da = hyperbolic_gap(middle(other, a), target);
                let db = hyperbolic_gap(middle(other, b), target);
                da.total_cmp(&db)
            })
            .unwrap_or(0)
    }
}

/// Returns the hyperboloid coordinates of a disk point, rounded, as a lookup key.
#[expect(
    clippy::cast_possible_truncation,
    reason = "keys are rounded on purpose"
)]
fn key(z: Complex) -> (i64, i64) {
    let scale = 2.0 / (1.0 - z.norm_sqr());

    (
        (z.re * scale * 1e6).round() as i64,
        (z.im * scale * 1e6).round() as i64,
    )
}

/// Returns a quantity that grows with the hyperbolic distance of two disk points.
fn hyperbolic_gap(a: Complex, b: Complex) -> f64 {
    (a - b).norm_sqr() / ((1.0 - a.norm_sqr()) * (1.0 - b.norm_sqr()))
}

/// Converts a small count to a float.
#[expect(clippy::cast_precision_loss, reason = "side counts are tiny")]
const fn to_f64(n: usize) -> f64 {
    n as f64
}

/// A complex number.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Complex {
    /// Real part.
    re: f64,
    /// Imaginary part.
    im: f64,
}

impl Complex {
    /// Zero.
    const ZERO: Self = Self { re: 0.0, im: 0.0 };

    /// One.
    const ONE: Self = Self { re: 1.0, im: 0.0 };

    /// Returns the number with length `r` at `angle` radians.
    fn polar(r: f64, angle: f64) -> Self {
        Self {
            re: r * angle.cos(),
            im: r * angle.sin(),
        }
    }

    /// Returns the complex conjugate.
    const fn conj(self) -> Self {
        Self {
            re: self.re,
            im: -self.im,
        }
    }

    /// Returns the squared length.
    fn norm_sqr(self) -> f64 {
        self.re.mul_add(self.re, self.im * self.im)
    }
}

impl Add for Complex {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            re: self.re + other.re,
            im: self.im + other.im,
        }
    }
}

impl Sub for Complex {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self {
            re: self.re - other.re,
            im: self.im - other.im,
        }
    }
}

impl Neg for Complex {
    type Output = Self;

    fn neg(self) -> Self {
        Self {
            re: -self.re,
            im: -self.im,
        }
    }
}

impl Mul for Complex {
    type Output = Self;

    fn mul(self, other: Self) -> Self {
        Self {
            re: self.re.mul_add(other.re, -self.im * other.im),
            im: self.re.mul_add(other.im, self.im * other.re),
        }
    }
}

impl Div for Complex {
    type Output = Self;

    fn div(self, other: Self) -> Self {
        let n = other.norm_sqr();
        let z = self * other.conj();

        Self {
            re: z.re / n,
            im: z.im / n,
        }
    }
}

/// A Möbius map `z ↦ (a z + b) / (c z + d)` that keeps the unit disk.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Mobius {
    /// Coefficient of `z` above the line.
    a: Complex,
    /// Constant above the line.
    b: Complex,
    /// Coefficient of `z` below the line.
    c: Complex,
    /// Constant below the line.
    d: Complex,
}

impl Mobius {
    /// The map that leaves every point in place.
    const IDENTITY: Self = Self {
        a: Complex::ONE,
        b: Complex::ZERO,
        c: Complex::ZERO,
        d: Complex::ONE,
    };

    /// Returns the half-turn about the disk point `m`: the map to the origin, a turn by π,
    /// and back.
    fn half_turn(m: Complex) -> Self {
        let to_m = Self {
            a: Complex::ONE,
            b: m,
            c: m.conj(),
            d: Complex::ONE,
        };
        let from_m = Self {
            a: Complex::ONE,
            b: -m,
            c: -m.conj(),
            d: Complex::ONE,
        };
        let turn = Self {
            a: -Complex::ONE,
            b: Complex::ZERO,
            c: Complex::ZERO,
            d: Complex::ONE,
        };

        to_m.compose(&turn).compose(&from_m).normalised()
    }

    /// Returns the map that applies `other` first, then `self`.
    fn compose(&self, other: &Self) -> Self {
        Self {
            a: self.a * other.a + self.b * other.c,
            b: self.a * other.b + self.b * other.d,
            c: self.c * other.a + self.d * other.c,
            d: self.c * other.b + self.d * other.d,
        }
        .normalised()
    }

    /// Returns the same map with its coefficients scaled so `|d| = 1`, which keeps long
    /// products from overflowing.
    fn normalised(self) -> Self {
        let scale = self.d.norm_sqr().sqrt().recip();
        let s = Complex { re: scale, im: 0.0 };

        Self {
            a: self.a * s,
            b: self.b * s,
            c: self.c * s,
            d: self.d * s,
        }
    }

    /// Returns the image of `z`.
    fn apply(&self, z: Complex) -> Complex {
        (self.a * z + self.b) / (self.c * z + self.d)
    }

    /// Returns the point a half-turn leaves in place: the image of the origin under its
    /// conjugating map, which for `half_turn(m)` is `m`.
    fn fixed_point(&self) -> Complex {
        // A half-turn about m maps 0 to 2m / (1 + |m|²); invert that for m.
        let w = self.apply(Complex::ZERO);
        let n = w.norm_sqr();
        let factor = if n < 1e-300 {
            0.0
        } else {
            (1.0 - (1.0 - n).sqrt()) / n
        };

        Complex {
            re: w.re * factor,
            im: w.im * factor,
        }
    }
}
