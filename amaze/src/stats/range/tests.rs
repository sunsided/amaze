//! Tests of the expressive range.

use super::ExpressiveRange;
use crate::generators::{MazeGenerator, RecursiveBacktracker, Wilson};
use crate::stats::Texture;
use crate::topology::SquareTopology;

#[test]
fn samples_land_in_their_bins() {
    let range = ExpressiveRange {
        samples: vec![
            (0, 0.0, 0.0),
            (1, 1.0, 1.0),
            (2, 0.49, 0.51),
            (3, 2.0, 0.5),
            (4, f64::NAN, 0.5),
        ],
    };
    let histogram = range.histogram(2, 0.0..=1.0, 0.0..=1.0);

    assert_eq!(histogram, vec![vec![1, 0], vec![1, 1]]);
}

#[test]
fn values_on_a_bin_edge_start_the_upper_bin() {
    let range = ExpressiveRange {
        samples: vec![(0, 0.5, 0.5), (1, 0.3, 0.7), (2, 0.9, 0.1)],
    };

    // 0.5 is the edge between the two bins of 0.1..=0.9; 0.9 is the upper bound.
    assert_eq!(
        range.histogram(2, 0.1..=0.9, 0.1..=0.9),
        vec![vec![0, 1], vec![1, 1]]
    );
    // Thirds do not divide evenly in binary; the edge at 0.3 must still hold.
    let thirds = ExpressiveRange {
        samples: vec![(0, 0.3, 0.0)],
    };
    assert_eq!(thirds.histogram(3, 0.0..=0.9, 0.0..=0.9)[0], vec![0, 1, 0]);
}

#[test]
#[expect(clippy::cast_precision_loss, reason = "the seeds are below 3")]
fn degenerate_histograms_are_empty() {
    let range = ExpressiveRange::sample(0..3, |s| (s as f64, 0.0));

    assert_eq!(
        range.histogram(0, 0.0..=1.0, 0.0..=1.0),
        Vec::<Vec<usize>>::new()
    );
    assert_eq!(
        range.histogram(4, 1.0..=1.0, 0.0..=1.0),
        Vec::<Vec<usize>>::new()
    );
}

#[test]
#[expect(clippy::cast_precision_loss, reason = "there are 30 samples")]
fn generators_occupy_different_regions() {
    let measure = |seed, backtracker: bool| {
        let size = SquareTopology::new(20, 20);
        let maze = if backtracker {
            RecursiveBacktracker::new(seed).generate(size)
        } else {
            Wilson::new(seed).generate(size)
        };
        let t = Texture::measure(&maze);
        (t.dead_end_ratio, t.river)
    };
    let backtracker = ExpressiveRange::sample(0..30, |s| measure(s, true));
    let wilson = ExpressiveRange::sample(0..30, |s| measure(s, false));

    let mean =
        |r: &ExpressiveRange| r.samples.iter().map(|s| s.1).sum::<f64>() / r.samples.len() as f64;
    assert!(mean(&backtracker) < mean(&wilson));
    let max_backtracker = backtracker.samples.iter().map(|s| s.1).fold(0.0, f64::max);
    let min_wilson = wilson.samples.iter().map(|s| s.1).fold(1.0, f64::min);
    assert!(max_backtracker < min_wilson, "the ranges overlap");
}

#[test]
#[expect(clippy::cast_precision_loss, reason = "the seeds are below 10")]
fn csv_lists_every_sample() {
    let csv = ExpressiveRange::sample([7, 9], |s| (s as f64, 0.5)).to_csv("a", "b");

    assert_eq!(csv, "seed,a,b\n7,7,0.5\n9,9,0.5\n");
}
