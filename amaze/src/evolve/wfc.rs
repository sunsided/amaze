//! Evolutionary Wave Function Collapse: evolve the small input sample, not the output.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use crate::automaton::{CellularAutomaton, Rule};
use crate::collections::HashMap;
use crate::topology::SquareTopology;
use crate::wfc::OverlappingModel;
use evolutionary_planning::ga::{Config, Ga, Operators};
use evolutionary_planning::operators::NoRepair;
use evolutionary_planning::operators::discrete::{BitFlip, RandomBits};
use evolutionary_planning::operators::selection::Tournament;
use evolutionary_planning::operators::sequence::UniformCrossover;
use evolutionary_planning::{Limits, SplitMix64};

/// Cost of a sample whose output could not be generated.
const CONTRADICTION: f64 = 10.0;

/// Cost per floor region beyond the first.
const PER_REGION: f64 = 0.02;

/// The sample a search kept and the map it generates.
#[derive(Debug, Clone, PartialEq)]
pub struct EvolvedSample {
    /// The sample, rows of `#` (wall) and `.` (floor).
    pub sample: Vec<String>,
    /// The generated map, rows of `#` and `.`.
    pub output: Vec<String>,
    /// Share of the output that is floor.
    pub open: f64,
    /// Number of 4-connected floor regions in the output.
    pub regions: usize,
}

/// Evolves the input of overlapping Wave Function Collapse, after Rajesh, Khalifa and
/// Togelius, *Evolutionary Wave Function Collapse* (2026).
///
/// A genome is a small square bitmap of walls and floor. The overlapping model learns its
/// 3 × 3 patterns and generates a map, and the map is scored: how far its floor share is
/// from the target, plus a little per floor region beyond the first, plus a large penalty
/// when generation runs into contradictions. A genetic algorithm searches the bitmaps, so
/// the propagation keeps WFC's local style while the sample is tuned for a global goal
/// that WFC itself cannot express.
///
/// Needs the `evolve` feature.
///
/// # Examples
///
/// ```
/// use amaze::evolve::SampleEvolver;
///
/// let best = SampleEvolver::new(6).with_output(24, 16).with_evaluations(60).run(1);
/// assert_eq!(best.sample.len(), 6);
/// assert_eq!(best.output.len(), 16);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SampleEvolver {
    /// Side of the sample in tiles, at least 3.
    side: usize,
    /// Width of the generated map.
    width: usize,
    /// Height of the generated map.
    height: usize,
    /// Floor share the search aims for, in `0..=1`.
    target_open: f64,
    /// Number of samples to try.
    evaluations: u64,
}

impl SampleEvolver {
    /// Creates a search over `side × side` samples (at least 3) for 40 × 24 maps that are
    /// half floor, with 300 evaluations.
    #[must_use]
    pub fn new(side: usize) -> Self {
        Self {
            side: side.max(3),
            width: 40,
            height: 24,
            target_open: 0.5,
            evaluations: 300,
        }
    }

    /// Sets the size of the generated map.
    #[must_use]
    pub const fn with_output(mut self, width: usize, height: usize) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// Sets the floor share to aim for, clamped to `0..=1`.
    #[must_use]
    pub const fn with_target_open(mut self, share: f64) -> Self {
        self.target_open = share.clamp(0.0, 1.0);
        self
    }

    /// Sets the number of samples to try.
    #[must_use]
    pub const fn with_evaluations(mut self, evaluations: u64) -> Self {
        self.evaluations = evaluations;
        self
    }

    /// Runs the search, seeded with `seed`, and returns the best sample with its map. The
    /// map of every sample is generated with the same seed, so a sample's score is
    /// reproducible.
    #[must_use]
    pub fn run(&self, seed: u64) -> EvolvedSample {
        let mut ga = Ga::new(
            Config {
                population_size: 16,
                ..Config::default()
            },
            Operators {
                init: RandomBits {
                    len: self.side * self.side,
                },
                selection: Tournament { size: 2 },
                crossover: UniformCrossover { swap: 0.5 },
                mutation: BitFlip::default(),
                repair: NoRepair,
            },
        );
        // Crossover of equal parents and mutation that flips nothing repeat genomes.
        let mut costs: HashMap<Vec<bool>, f64> = HashMap::new();
        let mut cost = |bits: &Vec<bool>| {
            *costs
                .entry(bits.clone())
                .or_insert_with(|| self.cost(&self.decode(bits, seed)))
        };
        let outcome = ga.run(
            &mut cost,
            &mut Limits::evaluations(self.evaluations.max(1)),
            &mut (),
            &mut SplitMix64::new(seed),
        );
        let best = outcome.best_genome().cloned().unwrap_or_default();

        self.decode(&best, seed)
    }

    /// Turns a bitmap into its sample and generates and measures the sample's map; a map
    /// that ran into contradictions comes back empty.
    fn decode(&self, bits: &[bool], seed: u64) -> EvolvedSample {
        let sample: Vec<String> = bits
            .chunks(self.side)
            .map(|row| {
                row.iter()
                    .map(|&wall| if wall { '#' } else { '.' })
                    .collect()
            })
            .collect();
        let output = OverlappingModel::learn_with(&sample.join("\n"), 3, 2, true)
            .ok()
            .and_then(|model| {
                model
                    .with_attempts(2)
                    .with_budget(10)
                    .generate(self.width, self.height, seed)
                    .ok()
            })
            .unwrap_or_default();
        let (open, regions) = measure(&output);

        EvolvedSample {
            sample,
            output,
            open,
            regions,
        }
    }

    /// Returns the cost of a decoded sample: distance from the target floor share, plus a
    /// little per extra region, or the contradiction penalty when there is no map.
    #[expect(clippy::cast_precision_loss, reason = "region counts are small")]
    fn cost(&self, sample: &EvolvedSample) -> f64 {
        if sample.output.is_empty() {
            return CONTRADICTION;
        }

        (sample.open - self.target_open).abs()
            + PER_REGION * sample.regions.saturating_sub(1) as f64
    }
}

/// Returns the floor share and the number of 4-connected floor regions of `rows`.
#[expect(clippy::cast_precision_loss, reason = "map sizes are small")]
fn measure(rows: &[String]) -> (f64, usize) {
    let (height, width) = (rows.len(), rows.first().map_or(0, |r| r.chars().count()));
    if width * height == 0 {
        return (0.0, 0);
    }

    let mut walls = CellularAutomaton::new(SquareTopology::new(width, height), Rule::FOUR_FIVE);
    let tiles = rows.iter().flat_map(|row| row.chars());
    let mut open = 0;
    for (cell, tile) in tiles.enumerate() {
        walls.set_alive(cell, tile != '.');
        open += usize::from(tile == '.');
    }

    (
        open as f64 / (width * height) as f64,
        walls.open_region_count(),
    )
}
