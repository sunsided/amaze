//! Tests of crowds.

use super::{Crowd, Planner};
use crate::city::BlockCity;
use crate::dungeon::{BspDungeon, CaveDungeon};

/// Asserts that no two agents share a tile at one step or swap tiles in one step, and
/// that every step moves at most one tile.
fn assert_collision_free(crowd: &Crowd) {
    for time in 0..=crowd.makespan() {
        let now = crowd.positions_at(time);
        let next = crowd.positions_at(time + 1);
        for a in 0..now.len() {
            assert!(now[a].x.abs_diff(next[a].x) + now[a].y.abs_diff(next[a].y) <= 1);
            for b in a + 1..now.len() {
                assert_ne!(now[a], now[b], "agents {a} and {b} meet at step {time}");
                assert!(
                    !(now[a] == next[b] && now[b] == next[a]),
                    "agents {a} and {b} swap at step {time}"
                );
            }
        }
    }
}

#[test]
fn every_planner_keeps_agents_apart() {
    let cave = CaveDungeon::new(5).generate(40, 30);
    for planner in [Planner::Pibt, Planner::Whca, Planner::Cbs] {
        let agents = if planner == Planner::Cbs { 4 } else { 25 };
        let crowd = Crowd::on_dungeon(&cave, agents, 3, planner).unwrap();

        assert_eq!(crowd.paths().len(), agents, "{planner:?}");
        assert_collision_free(&crowd);
    }
}

#[test]
fn traffic_stays_on_roads() {
    let city = BlockCity::new(2).generate(48, 32);
    let crowd = Crowd::on_roads(&city, 15, 1, Planner::Pibt).unwrap();

    assert_collision_free(&crowd);
    for path in crowd.paths() {
        assert!(
            path.iter()
                .all(|&c| city.get(c).and_then(crate::city::CityTile::road).is_some())
        );
    }
}

#[test]
#[expect(
    clippy::cast_precision_loss,
    reason = "test map coordinates are below 2^23"
)]
fn interpolation_moves_halfway() {
    let dungeon = BspDungeon::new(1).generate(40, 30);
    let crowd = Crowd::on_dungeon(&dungeon, 5, 2, Planner::Pibt).unwrap();
    let (a, b) = (crowd.positions_at(1)[0], crowd.positions_at(2)[0]);
    let half = crowd.positions_between(1.5)[0];

    assert!((half.0 - (a.x + b.x) as f32 / 2.0 - 0.5).abs() < 1e-5);
    assert!((half.1 - (a.y + b.y) as f32 / 2.0 - 0.5).abs() < 1e-5);
}

#[test]
fn crowded_maps_are_refused() {
    let dungeon = BspDungeon::new(1).generate(40, 30);

    assert_eq!(Crowd::on_dungeon(&dungeon, 10_000, 1, Planner::Pibt), None);
    assert_eq!(Crowd::on_dungeon(&dungeon, 0, 1, Planner::Pibt), None);
}

#[test]
fn crowding_delays_agents() {
    let cave = CaveDungeon::new(5).generate(40, 30);
    let alone = Crowd::on_dungeon(&cave, 1, 2, Planner::Pibt).unwrap();
    let crowd = Crowd::on_dungeon(&cave, 60, 2, Planner::Pibt).unwrap();

    assert!((alone.delay() - 1.0).abs() < 1e-12);
    assert!(crowd.delay() > 1.0);
}
