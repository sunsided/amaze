//! Edge weights for minimum-spanning-tree generators.

use crate::prelude_alloc::*;
use crate::topology::{CellId, Point2, Topology};
use rand::RngExt;
use rand::rngs::StdRng;

/// How the passages of a minimum-spanning-tree generator are weighted; lighter passages
/// open first.
///
/// Every weight starts as a random number in `0..1`, so mazes stay random; the variants
/// shape them on top.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum EdgeWeights {
    /// Random weights only; textures like the plain algorithm.
    #[default]
    Uniform,
    /// Subtracts `bias` times how horizontal the passage is (from cell centre to cell
    /// centre). Positive values favour long horizontal runs ("rivers"), negative values
    /// vertical ones; `-1..=1` covers the useful range.
    Directional {
        /// Preference for horizontal passages.
        bias: f32,
    },
    /// Blends the random weight with a smooth value-noise field sampled at the passage's
    /// midpoint, which gives swirls and regions of similar texture.
    Noise {
        /// Noise features per layout unit; around `0.1` to `0.3` for cell-sized units.
        frequency: f32,
        /// Share of the noise in the weight, `0..=1`.
        strength: f32,
    },
}

/// A passage with its weight: `(cell, slot, neighbour, weight)`, listed once with
/// `cell < neighbour`.
pub(super) type WeightedEdge = (CellId, usize, CellId, f32);

impl EdgeWeights {
    /// Weighs every passage of `topology` once, drawing the random part from `rng` and the
    /// noise lattice from `seed`.
    pub(super) fn weigh<T: Topology>(
        self,
        topology: &T,
        rng: &mut StdRng,
        seed: u64,
    ) -> Vec<WeightedEdge> {
        let mut edges = Vec::new();
        for cell in topology.cells() {
            for (slot, neighbour) in topology.neighbour_slots(cell) {
                if cell < neighbour {
                    let (a, b) = (topology.cell_centre(cell), topology.cell_centre(neighbour));
                    edges.push((cell, slot, neighbour, self.weight(rng.random(), a, b, seed)));
                }
            }
        }

        edges
    }

    /// Returns the weight of the passage between centres `a` and `b`, given its random part.
    fn weight(self, random: f32, a: Point2, b: Point2, seed: u64) -> f32 {
        match self {
            Self::Uniform => random,
            Self::Directional { bias } => {
                let (dx, dy) = (b.x - a.x, b.y - a.y);
                let length = dx.mul_add(dx, dy * dy);
                let horizontal = if length > 0.0 { dx * dx / length } else { 0.0 };
                bias.mul_add(-horizontal, random)
            }
            Self::Noise {
                frequency,
                strength,
            } => {
                let x = f32::midpoint(a.x, b.x) * frequency;
                let y = f32::midpoint(a.y, b.y) * frequency;
                strength * value_noise(x, y, seed) + (1.0 - strength) * random
            }
        }
    }
}

/// Smooth value noise in `0..1`: random values on the integer lattice, blended with a
/// smoothstep between them.
fn value_noise(x: f32, y: f32, seed: u64) -> f32 {
    let (fx, fy) = (x.floor(), y.floor());
    let (ix, iy) = (lattice_index(fx), lattice_index(fy));
    let (tx, ty) = (smoothstep(x - fx), smoothstep(y - fy));
    let at = |dx: i64, dy: i64| lattice_value(ix + dx, iy + dy, seed);

    let top = (at(1, 0) - at(0, 0)).mul_add(tx, at(0, 0));
    let bottom = (at(1, 1) - at(0, 1)).mul_add(tx, at(0, 1));

    (bottom - top).mul_add(ty, top)
}

/// Converts a floored noise coordinate to a lattice index.
#[expect(
    clippy::cast_possible_truncation,
    reason = "noise coordinates are cell positions times a small frequency, far inside i64"
)]
fn lattice_index(floored: f32) -> i64 {
    floored as i64
}

/// Returns `3t² - 2t³`, which eases `0..1` in and out.
fn smoothstep(t: f32) -> f32 {
    t * t * 2.0_f32.mul_add(-t, 3.0)
}

/// Returns a pseudo-random value in `0..1` for the lattice point `(x, y)`.
#[expect(
    clippy::cast_sign_loss,
    reason = "the hash mixes the two's-complement bits of x and y; the sign carries no meaning"
)]
#[expect(
    clippy::cast_precision_loss,
    reason = "both operands are below 2^24 and fit an f32 mantissa exactly"
)]
fn lattice_value(x: i64, y: i64, seed: u64) -> f32 {
    let mut z = seed
        ^ (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;

    // The top 24 bits fit an f32 mantissa exactly.
    (z >> 40) as f32 / (1_u64 << 24) as f32
}
