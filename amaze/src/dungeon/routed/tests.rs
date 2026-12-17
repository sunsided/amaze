//! Tests of routed rooms.

use super::RoutedRooms;
use crate::collections::{HashSet, VecDeque};
use crate::dungeon::DungeonGrid;
use crate::grid_coord_2d::GridCoord2D;

/// Returns how many floor tiles are 4-connected to `start`.
fn reach(dungeon: &DungeonGrid, start: GridCoord2D) -> usize {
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
fn every_room_is_reachable() {
    for (seed, (width, height)) in (0..24).zip([(80, 50), (60, 30), (120, 40)].into_iter().cycle())
    {
        let dungeon = RoutedRooms::new(seed).generate(width, height);
        assert!(dungeon.floor_count() > 0, "seed {seed} carved nothing");
        let start = dungeon
            .floor_iter()
            .min_by_key(|c| (c.y, c.x))
            .expect("rooms");

        assert_eq!(reach(&dungeon, start), dungeon.floor_count(), "seed {seed}");
    }
}

#[test]
fn loops_add_corridors() {
    let tree = RoutedRooms::new(4).with_loop_share(0.0).generate(90, 60);
    let loops = RoutedRooms::new(4).with_loop_share(1.0).generate(90, 60);

    assert!(loops.floor_count() > tree.floor_count());
}

#[test]
fn small_maps_stay_empty_and_seeds_repeat() {
    assert_eq!(RoutedRooms::new(1).generate(10, 30).floor_count(), 0);
    assert_eq!(
        RoutedRooms::new(3).generate(70, 40),
        RoutedRooms::new(3).generate(70, 40)
    );
}

#[test]
fn sizes_just_above_the_room_margin_do_not_panic() {
    for size in 20..=22 {
        for seed in 0..20 {
            let _ = RoutedRooms::new(seed).generate(size, size);
        }
    }

    let _ = RoutedRooms::new(1).generate(60, 20);
}

/// This seed used to draw a swastika of corridors around the crossing at (17, 9). The arm to
/// the room on its left is filled in now, and the corridor along row 7 still leads there.
#[test]
fn accidental_pinwheels_are_broken() {
    let dungeon = RoutedRooms::new(833_266).generate(80, 50);
    let floor = |x, y| dungeon.is_floor(GridCoord2D::new(x, y));

    assert!(floor(17, 8) && floor(17, 9) && floor(17, 10) && floor(18, 9));
    assert!(!floor(16, 9));
    assert!((14..=17).all(|x| floor(x, 7)));
}
