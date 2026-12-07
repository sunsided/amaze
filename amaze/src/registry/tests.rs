//! Tests of the generator registry.

use super::{Category, Map, ParamKind, QueryError, Value, all, find};
use crate::topology::Topology;
use std::collections::HashSet;

#[test]
fn ids_are_unique_kebab_case() {
    let mut seen = HashSet::new();
    for generator in all() {
        assert!(seen.insert(generator.id), "{} twice", generator.id);
        assert!(
            generator
                .id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
            "{}",
            generator.id
        );
        let mut keys = HashSet::from(["seed", "w", "h"]);
        for param in generator.params {
            assert!(
                keys.insert(param.id),
                "{}: {} twice",
                generator.id,
                param.id
            );
        }
    }
}

#[test]
fn defaults_lie_in_range() {
    for generator in all() {
        for param in generator.params {
            assert_eq!(
                param.clamp(param.default),
                param.default,
                "{}.{}",
                generator.id,
                param.id
            );
            if let ParamKind::Int { min, .. } = param.kind {
                assert!(min >= 0, "{}.{} feeds a count", generator.id, param.id);
            }
        }
    }
}

#[test]
fn every_generator_draws_its_category() {
    for generator in all() {
        let mut settings = generator.default_settings();
        settings.seed = 3;
        let map = generator.generate(&settings);
        let matches = matches!(
            (generator.category, &map),
            (Category::Maze, Map::Maze(_))
                | (Category::Dungeon, Map::Dungeon(_))
                | (Category::City, Map::City(_))
        );

        assert!(matches, "{}", generator.id);
        assert_eq!(
            map,
            generator.generate(&settings),
            "{} is not deterministic",
            generator.id
        );
    }
}

#[test]
fn bad_values_fall_back() {
    let caves = find("caves").expect("registered");
    let mut settings = caves.default_settings();
    settings.values = vec![Value::Bool(true), Value::Int(1_000)];

    let clamped = caves.generate(&settings);
    settings.values = vec![Value::Float(0.45), Value::Int(20)];

    assert_eq!(clamped, caves.generate(&settings));
}

#[test]
fn queries_round_trip() {
    for generator in all() {
        let mut settings = generator.default_settings();
        settings.seed = 99;
        settings.width = 17;

        assert_eq!(
            generator.parse_query(&generator.to_query(&settings)),
            Ok(settings)
        );
    }
}

#[test]
fn queries_keep_defaults_and_reject_garbage() {
    let city = find("block-city").expect("registered");

    assert_eq!(city.parse_query("#"), Ok(city.default_settings()));
    assert_eq!(
        city.parse_query("?river=1").map(|s| s.values[2]),
        Ok(Value::Bool(true))
    );
    assert_eq!(
        city.parse_query("colour=red"),
        Err(QueryError::UnknownKey("colour".into()))
    );
    assert_eq!(
        city.parse_query("seed=x"),
        Err(QueryError::BadValue("seed".into()))
    );
}

#[test]
fn braiding_removes_dead_ends() {
    let maze = find("recursive-backtracker").expect("registered");
    let mut settings = maze.default_settings();
    let dead_ends = |map: Map| match map {
        Map::Maze(grid) => (0..grid.topology().cell_count())
            .filter(|&c| grid.open_neighbours(c).count() == 1)
            .count(),
        _ => unreachable!(),
    };

    let perfect = dead_ends(maze.generate(&settings));
    settings.values[0] = Value::Float(1.0);

    assert!(perfect > 0);
    assert_eq!(dead_ends(maze.generate(&settings)), 0);
}

#[test]
fn extreme_settings_never_panic() {
    for generator in all() {
        let params = generator.params;
        let extremes = |param: &super::Param, high: bool| match param.kind {
            ParamKind::Int { min, max } => Value::Int(if high { max } else { min }),
            ParamKind::Float { min, max } => Value::Float(if high { max } else { min }),
            ParamKind::Bool => Value::Bool(high),
            ParamKind::Choice(options) => Value::Choice(if high { options.len() - 1 } else { 0 }),
        };
        // Every parameter low or high, by the bits of `mask`; at most 64 combinations.
        for mask in 0..1_u32 << params.len().min(6) {
            let mut settings = generator.default_settings();
            (settings.width, settings.height) = (24, 18);
            settings.values = params
                .iter()
                .enumerate()
                .map(|(i, p)| extremes(p, mask >> i.min(31) & 1 == 1))
                .collect();
            let _ = generator.generate(&settings);
        }
    }
}
