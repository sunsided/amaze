//! Tests of ant caves.

use super::AntCaves;
use crate::collections::{HashSet, VecDeque};
use crate::dungeon::DungeonGrid;
use crate::grid_coord_2d::GridCoord2D;

/// Returns how many floor tiles are 4-connected to the first floor tile.
fn reach(dungeon: &DungeonGrid) -> usize {
    let start = dungeon.floor_iter().next().expect("some floor");
    let mut seen = HashSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some(at) = queue.pop_front() {
        for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
            let (Some(x), Some(y)) = (at.x.checked_add_signed(dx), at.y.checked_add_signed(dy))
            else {
                continue;
            };
            let next = GridCoord2D::new(x, y);
            if dungeon.is_floor(next) && seen.insert(next) {
                queue.push_back(next);
            }
        }
    }

    seen.len()
}

#[test]
fn every_rule_digs_one_connected_cave() {
    for (seed, rule) in [(1, "RL"), (2, "LLRR"), (3, "RLR"), (4, "LRRRRRLLR")] {
        let caves = AntCaves::new(seed).with_rule(rule).generate(60, 40);
        let floor = caves.floor_count();

        assert!(floor > 200, "{rule}: {floor}");
        assert_eq!(reach(&caves), floor, "{rule}");
        let border = (0..60)
            .flat_map(|x| [(x, 0), (x, 39)])
            .chain((0..40).flat_map(|y| [(0, y), (59, y)]));
        assert!(
            border
                .into_iter()
                .all(|(x, y)| !caves.is_floor(GridCoord2D::new(x, y))),
            "{rule}"
        );
    }
}

#[test]
fn same_seed_gives_same_caves_and_tiny_maps_stay_solid() {
    let ants = AntCaves::new(5).with_ants(2).with_steps(3_000);

    assert_eq!(ants.generate(40, 30), ants.generate(40, 30));
    assert_eq!(ants.generate(4, 30).floor_count(), 0);
}

#[test]
#[should_panic(expected = "only L and R")]
fn bad_rules_are_refused() {
    let _ = AntCaves::new(1).with_rule("RX");
}
