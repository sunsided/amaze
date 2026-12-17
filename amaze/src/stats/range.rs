//! Expressive range: how a generator's output spreads over two metrics across seeds.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use core::fmt::Write as _;
use core::ops::RangeInclusive;

/// The expressive range of a generator (Smith & Whitehead): one point per seed in the
/// plane of two metrics, binned into a 2D histogram. Generators whose histograms cover
/// different regions make different kinds of maps; a narrow blob means every seed looks
/// alike.
///
/// # Examples
///
/// ```
/// use amaze::generators::{MazeGenerator, RecursiveBacktracker};
/// use amaze::stats::{ExpressiveRange, Texture};
/// use amaze::topology::SquareTopology;
///
/// let range = ExpressiveRange::sample(0..50, |seed| {
///     let texture = Texture::measure(&RecursiveBacktracker::new(seed).generate(SquareTopology::new(16, 16)));
///     (texture.dead_end_ratio, texture.solution_ratio)
/// });
/// let histogram = range.histogram(10, 0.0..=1.0, 0.0..=1.0);
/// assert_eq!(histogram.iter().flatten().sum::<usize>(), 50);
/// assert!(range.to_csv("dead_ends", "solution").starts_with("seed,dead_ends,solution\n0,"));
/// ```
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ExpressiveRange {
    /// The seeds with their two metrics, in sampling order.
    pub samples: Vec<(u64, f64, f64)>,
}

impl ExpressiveRange {
    /// Calls `metrics` with every seed and keeps the two values it returns.
    pub fn sample(
        seeds: impl IntoIterator<Item = u64>,
        mut metrics: impl FnMut(u64) -> (f64, f64),
    ) -> Self {
        let samples = seeds
            .into_iter()
            .map(|seed| {
                let (x, y) = metrics(seed);
                (seed, x, y)
            })
            .collect();

        Self { samples }
    }

    /// Returns the counts of a `bins` × `bins` histogram over `x` and `y`, indexed
    /// `[row][column]` with the row from `y` and the column from `x`, both growing with the
    /// value. The upper bounds fall into the last bin; samples outside the ranges, NaN
    /// included, are left out. An empty or reversed range, or zero bins, gives no bins.
    #[must_use]
    pub fn histogram(
        &self,
        bins: usize,
        x: RangeInclusive<f64>,
        y: RangeInclusive<f64>,
    ) -> Vec<Vec<usize>> {
        let valid = |r: &RangeInclusive<f64>| r.start() < r.end();
        if bins == 0 || !valid(&x) || !valid(&y) {
            return Vec::new();
        }

        let mut counts = vec![vec![0; bins]; bins];
        let bin = |value: f64, range: &RangeInclusive<f64>| {
            // Compare against the bin edges themselves, so a value on an edge lands in the
            // bin that edge starts however the division rounds.
            let (start, span) = (*range.start(), range.end() - range.start());
            #[expect(clippy::cast_precision_loss, reason = "bin counts are small")]
            let edge = |k: usize| start + span * k as f64 / bins as f64;
            (1..bins).take_while(|&k| value >= edge(k)).count()
        };

        for &(_, vx, vy) in self
            .samples
            .iter()
            .filter(|&&(_, vx, vy)| x.contains(&vx) && y.contains(&vy))
        {
            counts[bin(vy, &y)][bin(vx, &x)] += 1;
        }

        counts
    }

    /// Returns the samples as CSV with a header: `seed`, then the two metrics under the
    /// given names. Values are written as Rust prints them, so non-finite measures appear
    /// as `NaN`, `inf` or `-inf`.
    #[must_use]
    pub fn to_csv(&self, x_name: &str, y_name: &str) -> String {
        let mut csv = format!("seed,{x_name},{y_name}\n");
        for (seed, x, y) in &self.samples {
            let _ = writeln!(csv, "{seed},{x},{y}");
        }

        csv
    }
}
