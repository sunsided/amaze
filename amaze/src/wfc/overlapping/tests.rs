//! Tests of the overlapping model.

use super::OverlappingModel;
use crate::collections::HashSet;
use crate::wfc::{SampleError, WfcError, samples};

/// Returns every `n × n` window of `rows`.
fn windows(rows: &[String], n: usize) -> HashSet<Vec<char>> {
    let grid: Vec<Vec<char>> = rows.iter().map(|r| r.chars().collect()).collect();
    let mut windows = HashSet::new();
    for y in 0..=grid.len() - n {
        for x in 0..=grid[0].len() - n {
            windows.insert((0..n * n).map(|i| grid[y + i / n][x + i % n]).collect());
        }
    }

    windows
}

#[test]
fn every_output_window_is_a_learned_pattern() {
    for sample in [samples::DUNGEON, samples::CAVE, samples::CITY] {
        let model = OverlappingModel::learn(sample, 3).unwrap();
        let learned: HashSet<Vec<char>> = model.patterns.iter().cloned().collect();
        for seed in 0..3 {
            let rows = model.generate(30, 20, seed).unwrap();
            assert!(windows(&rows, 3).is_subset(&learned), "seed {seed}");
        }
    }
}

#[test]
fn a_checkerboard_has_two_patterns() {
    let model = OverlappingModel::learn("ab\nba\n", 2).unwrap();
    let rows: Vec<Vec<char>> = model
        .generate(6, 4, 1)
        .unwrap()
        .iter()
        .map(|r| r.chars().collect())
        .collect();

    assert_eq!(model.pattern_count(), 2);
    for (y, row) in rows.iter().enumerate() {
        for (x, &c) in row.iter().enumerate() {
            assert_eq!(c == rows[0][0], (x + y) % 2 == 0, "({x}, {y})");
        }
    }
}

#[test]
fn symmetry_adds_patterns() {
    let one = OverlappingModel::learn_with(samples::DUNGEON, 3, 1, true).unwrap();
    let all = OverlappingModel::learn_with(samples::DUNGEON, 3, 8, true).unwrap();

    assert!(all.pattern_count() > one.pattern_count());
}

#[test]
fn bad_samples_are_rejected() {
    assert_eq!(OverlappingModel::learn("", 2), Err(SampleError::Empty));
    assert_eq!(
        OverlappingModel::learn("ab\nabc\n", 2),
        Err(SampleError::Ragged)
    );
    assert_eq!(
        OverlappingModel::learn("ab\nab\n", 3),
        Err(SampleError::BadPatternSize)
    );
    assert_eq!(
        OverlappingModel::learn("ab\nab\n", 0),
        Err(SampleError::BadPatternSize)
    );
}

#[test]
fn same_seed_gives_same_output() {
    let model = OverlappingModel::learn(samples::CITY, 3).unwrap();

    assert_eq!(model.generate(24, 16, 4), model.generate(24, 16, 4));
}

#[test]
fn backtracking_finishes_a_large_cave() {
    // Restarting alone failed at this size: every attempt ran into a contradiction.
    let model = OverlappingModel::learn(samples::CAVE, 3)
        .unwrap()
        .with_attempts(0);
    let learned: HashSet<Vec<char>> = model.patterns.iter().cloned().collect();
    let rows = model.generate(100, 100, 0).unwrap();

    assert!(windows(&rows, 3).is_subset(&learned));
}
#[test]
fn a_non_periodic_sample_keeps_every_window_learned() {
    // The `bc` window has nothing to its east, so no output wider than 3 exists.
    let model = OverlappingModel::learn_with("abc\nabc\nabc\n", 2, 1, false).unwrap();

    assert_eq!(model.generate(4, 3, 1), Err(WfcError::Unsatisfiable));
    assert_eq!(model.generate(3, 3, 1).unwrap(), ["abc"; 3]);
}

#[test]
fn non_periodic_outputs_hold_only_learned_windows() {
    for sample in [samples::DUNGEON, samples::CAVE, samples::CITY] {
        let model = OverlappingModel::learn_with(sample, 3, 8, false).unwrap();
        let learned: HashSet<Vec<char>> = model.patterns.iter().cloned().collect();
        for seed in 0..3 {
            if let Ok(rows) = model.generate(30, 20, seed) {
                assert!(windows(&rows, 3).is_subset(&learned), "seed {seed}");
            }
        }
    }
}
