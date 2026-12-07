//! Tests of evolutionary WFC.

use super::{SampleEvolver, measure};

#[test]
fn evolution_beats_the_first_random_samples() {
    let first = SampleEvolver::new(6)
        .with_target_open(0.6)
        .with_evaluations(16);
    let longer = first.with_evaluations(400);
    let cost = |s: &super::EvolvedSample| first.cost(s);
    let (a, b) = (first.run(3), longer.run(3));

    assert!(cost(&b) <= cost(&a), "{} > {}", cost(&b), cost(&a));
    assert!(cost(&b) < 0.1, "{}", cost(&b));
    assert_eq!(longer.run(3), b);
}

#[test]
fn measures_floor_and_regions() {
    let rows = ["#..#".to_string(), "####".to_string(), "..##".to_string()];

    assert_eq!(measure(&rows), (4.0 / 12.0, 2));
    assert_eq!(measure(&[]), (0.0, 0));
}
