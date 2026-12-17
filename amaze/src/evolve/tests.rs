//! Tests of the MAP-Elites explorer.

use super::{Explorer, Measure, OpenTiles};
use crate::registry::find;

#[test]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "measures lie in 0..=1, so the bin is 0..=8"
)]
fn elites_spread_over_the_measures_and_rebuild() {
    let caves = find("caves").unwrap();
    let elites = Explorer::new(caves, [Measure::Open, Measure::DeadEnds])
        .with_size(32, 24)
        .with_evaluations(200)
        .run(3);
    let cells: crate::collections::HashSet<_> = elites
        .iter()
        .map(|e| e.measures.map(|m| (m * 8.0) as usize))
        .collect();

    assert!(cells.len() > 3);
    for elite in &elites {
        let open = OpenTiles::of(&caves.generate(&elite.settings));
        assert_eq!(
            [open.measure(Measure::Open), open.measure(Measure::DeadEnds)],
            elite.measures
        );
        assert!((0.0..=1.0).contains(&elite.disconnected));
    }
}

#[test]
fn perfect_mazes_are_connected_with_dead_ends() {
    let maze = find("recursive-backtracker").unwrap();
    let open = OpenTiles::of(&maze.generate(&maze.default_settings()));

    assert!(open.disconnected().abs() < 1e-12);
    assert!(open.measure(Measure::DeadEnds) > 0.0);
}

#[test]
fn same_seed_gives_same_archive() {
    let city = find("block-city").unwrap();
    let run = |seed| {
        Explorer::new(city, [Measure::Open, Measure::Junctions])
            .with_size(40, 30)
            .with_evaluations(60)
            .run(seed)
    };

    assert_eq!(run(5), run(5));
}

#[cfg(feature = "crowds")]
#[test]
fn braided_mazes_crowd_less_than_perfect_ones() {
    use crate::registry::Value;

    let maze = find("recursive-backtracker").unwrap();
    let mut settings = maze.default_settings();
    let perfect = OpenTiles::of(&maze.generate(&settings)).measure(Measure::Delay);
    let braid = maze.params.iter().position(|p| p.id == "braid").unwrap();
    settings.values[braid] = Value::Float(1.0);
    let braided = OpenTiles::of(&maze.generate(&settings)).measure(Measure::Delay);

    assert!((0.0..1.0).contains(&braided));
    assert!(braided < perfect, "{braided} vs {perfect}");
}
