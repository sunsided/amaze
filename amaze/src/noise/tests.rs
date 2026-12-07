//! Tests of the noise functions.

use super::Noise;

/// Returns samples on a 50 × 50 grid at a step of 0.173.
fn samples(f: impl Fn(f64, f64) -> f64) -> Vec<f64> {
    (0..2500)
        .map(|i| f(f64::from(i % 50) * 0.173, f64::from(i / 50) * 0.173))
        .collect()
}

#[test]
fn perlin_and_simplex_stay_in_range_and_vary() {
    let noise = Noise::new(3);
    for values in [
        samples(|x, y| noise.perlin(x, y)),
        samples(|x, y| noise.simplex(x, y)),
    ] {
        let (min, max) = values
            .iter()
            .fold((f64::MAX, f64::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
        let mean = values.iter().sum::<f64>() / 2500.0;

        assert!(min >= -1.0 && max <= 1.0);
        assert!(max - min > 0.8, "range {min}..{max}");
        assert!(mean.abs() < 0.15, "mean {mean}");
    }
}

#[test]
fn perlin_is_zero_on_the_lattice_and_continuous() {
    let noise = Noise::new(1);

    assert!(noise.perlin(4.0, -2.0).abs() < 1e-12);
    assert!((noise.perlin(1.5, 2.5) - noise.perlin(1.5001, 2.5)).abs() < 1e-3);
    assert!((noise.simplex(1.5, 2.5) - noise.simplex(1.5001, 2.5)).abs() < 1e-3);
}

#[test]
fn worley_distances_are_ordered_and_small() {
    let noise = Noise::new(9);
    for (f1, f2) in (0..500).map(|i| noise.worley(f64::from(i) * 0.37, f64::from(i % 13) * 0.71)) {
        assert!(0.0 <= f1 && f1 <= f2 && f2 < 2.0, "{f1} {f2}");
    }
}

#[test]
fn seeds_change_the_noise_and_fractals_stay_in_range() {
    let (a, b) = (Noise::new(1), Noise::new(2));

    assert_ne!(
        samples(|x, y| a.perlin(x, y)),
        samples(|x, y| b.perlin(x, y))
    );
    for value in samples(|x, y| a.fractal(x, y, 4, Noise::simplex)) {
        assert!((-1.0..=1.0).contains(&value));
    }
}
