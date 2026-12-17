//! Tests of the Moving AI formats.

use super::{MovingAiError, MovingAiMap, Scenario};
use crate::city::BlockCity;
use crate::dungeon::DrunkardsWalk;

/// Returns a map parsed from `rows`.
fn map(rows: &[&str]) -> MovingAiMap {
    let text = format!(
        "type octile\nheight {}\nwidth {}\nmap\n{}\n",
        rows.len(),
        rows[0].len(),
        rows.join("\n")
    );

    MovingAiMap::parse(&text).expect("valid map")
}

#[test]
fn diagonals_cost_root_two_and_never_cut_corners() {
    let open = map(&["...", "...", "..."]);
    let walled = map(&[".@.", "...", "..."]);

    assert!((open.octile_distances(0)[8] - 2.0 * core::f64::consts::SQRT_2).abs() < 1e-9);
    // The wall at (1, 0) forbids the diagonal from (0, 0), which would give 1 + √2.
    assert!((walled.octile_distances(0)[5] - 3.0).abs() < 1e-9);
}

#[test]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "optimal lengths are positive and small; the cast floors like the bucket rule"
)]
fn scenarios_join_reachable_tiles() {
    let split = map(&["..@..", "..@..", "..@.."]);
    let scenarios = split.scenarios("split.map", 50, 3);

    assert_eq!(scenarios.len(), 50);
    for s in &scenarios {
        assert!((s.start.0 < 2) == (s.goal.0 < 2), "{s:?} crosses the wall");
        assert_ne!(s.start, s.goal);
        assert!(s.optimal >= 1.0);
        assert_eq!(s.bucket, (s.optimal / 4.0) as usize);
    }
}

#[test]
fn closed_maps_give_no_scenarios() {
    assert_eq!(map(&["@@", "@."]).scenarios("closed.map", 5, 1), Vec::new());
}

#[test]
fn dungeons_and_cities_round_trip() {
    let dungeon = DrunkardsWalk::new(2).generate(30, 20);
    let city = BlockCity::new(2).with_river(true).generate(40, 30);
    let from_dungeon = MovingAiMap::from(&dungeon);
    let from_city = MovingAiMap::from(&city);

    assert_eq!(
        MovingAiMap::parse(&from_dungeon.to_string()),
        Ok(from_dungeon.clone())
    );
    assert_eq!(from_city.to_string(), city.to_moving_ai());
    let floors = (0..30 * 20)
        .filter(|&i| from_dungeon.is_passable(i % 30, i / 30))
        .count();
    assert_eq!(floors, dungeon.floor_count());
}

#[test]
fn malformed_input_is_rejected() {
    assert_eq!(
        MovingAiMap::parse("type octile\nheight 1\n"),
        Err(MovingAiError::Header)
    );
    for header in [
        "types octile\nheight 1\nwidth 1\nmap\n.\n",
        "type grid\nheight 1\nwidth 1\nmap\n.\n",
        "type octile\nwidth 1\nheight 1\nmap\n.\n",
        "type octile\nheight 1\nwidth 1\nmaps\n.\n",
    ] {
        assert_eq!(
            MovingAiMap::parse(header),
            Err(MovingAiError::Header),
            "{header}"
        );
    }
    assert_eq!(
        MovingAiMap::parse("type octile\nheight 2\nwidth 2\nmap\n..\n.\n"),
        Err(MovingAiError::Shape)
    );
    assert_eq!(
        Scenario::parse_all("version 1\n0\tm.map\t2\t2\t0\t0\t1\t1\n"),
        Err(MovingAiError::Scenario(2))
    );
}

#[test]
fn reads_crlf_files() {
    let text = "type octile\r\nheight 1\r\nwidth 2\r\nmap\r\n.@\r\n";

    assert_eq!(MovingAiMap::parse(text), Ok(map(&[".@"])));
}
