//! Tests of cyclic dungeons.

use super::mission::Mission;
use super::{CyclicDungeon, CyclicLayout};
use crate::collections::HashSet;
use crate::dungeon::TileType;
use crate::dungeon::carving::centre;
use crate::grid_coord_2d::GridCoord2D;
use rand::SeedableRng;
use rand::rngs::StdRng;

/// Walks the dungeon from the entrance, picking up keys and opening their doors, and
/// returns whether the goal is reached.
fn completes(layout: &CyclicLayout) -> bool {
    let mut held = HashSet::new();
    loop {
        let blocked: HashSet<GridCoord2D> = layout
            .doors
            .iter()
            .filter(|d| !held.contains(&d.lock))
            .map(|d| d.coord)
            .collect();
        let reach: HashSet<GridCoord2D> = walk(layout, &blocked);
        if reach.contains(&centre(layout.rooms[layout.goal])) {
            return true;
        }

        let before = held.len();
        for (lock, &room) in layout.keys.iter().enumerate() {
            if reach.contains(&centre(layout.rooms[room])) {
                held.insert(lock);
            }
        }

        if held.len() == before {
            return false;
        }
    }
}

/// Returns the floors reachable from the entrance without crossing `blocked` tiles.
fn walk(layout: &CyclicLayout, blocked: &HashSet<GridCoord2D>) -> HashSet<GridCoord2D> {
    let start = centre(layout.rooms[layout.start]);
    let mut seen = HashSet::from([start]);
    let mut stack = vec![start];
    while let Some(c) = stack.pop() {
        for (x, y) in [
            (c.x.wrapping_sub(1), c.y),
            (c.x + 1, c.y),
            (c.x, c.y.wrapping_sub(1)),
            (c.x, c.y + 1),
        ] {
            let next = GridCoord2D::new(x, y);
            if layout.grid.get(next) == Some(TileType::Floor)
                && !blocked.contains(&next)
                && seen.insert(next)
            {
                stack.push(next);
            }
        }
    }

    seen
}

#[test]
fn missions_contain_a_cycle_and_reach_every_room() {
    for seed in 0..50 {
        let mission = Mission::grow(6, 5, 10, &mut StdRng::seed_from_u64(seed));
        let rooms = mission.occupied.iter().filter(|&&o| o).count();

        assert!(mission.links.len() >= rooms, "seed {seed}: no cycle");
        assert_eq!(mission.reachable(usize::MAX).len(), rooms, "seed {seed}");
    }
}

#[test]
fn every_dungeon_can_be_completed() {
    for seed in 0..40 {
        let layout = CyclicDungeon::new(seed).generate(6, 5);

        assert!(completes(&layout), "seed {seed}");
        assert_eq!(layout.keys.len(), layout.doors.len());
    }
}

#[test]
fn crowded_missions_with_many_locks_can_be_completed() {
    let mut locks = 0;
    for seed in 0..40 {
        let layout = CyclicDungeon::new(seed)
            .with_rewrites(30)
            .with_cell_size(6)
            .generate(8, 7);
        locks += layout.doors.len();

        assert!(completes(&layout), "seed {seed}");
    }

    assert!(locks >= 80, "only {locks} locks");
}

#[test]
fn the_goal_needs_its_key() {
    for seed in 0..40 {
        let layout = CyclicDungeon::new(seed).generate(6, 5);
        if layout.doors.is_empty() {
            continue;
        }

        let all: HashSet<GridCoord2D> = layout.doors.iter().map(|d| d.coord).collect();
        assert!(
            !walk(&layout, &all).contains(&centre(layout.rooms[layout.goal])),
            "seed {seed}"
        );
    }
}

#[test]
fn every_floor_is_reachable_with_all_doors_open() {
    for seed in 0..20 {
        let layout = CyclicDungeon::new(seed).generate(5, 4);
        let floors = layout.grid.floor_count();

        assert_eq!(walk(&layout, &HashSet::new()).len(), floors, "seed {seed}");
    }
}

#[test]
fn rooms_do_not_overlap() {
    let layout = CyclicDungeon::new(9).with_rewrites(20).generate(7, 6);
    for (i, a) in layout.rooms.iter().enumerate() {
        for b in &layout.rooms[i + 1..] {
            assert!(!a.coords().any(|c| b.contains(c)));
        }
    }
}

#[test]
fn same_seed_gives_same_dungeon() {
    let rooms = |seed| CyclicDungeon::new(seed).generate(6, 5).rooms;

    assert_eq!(rooms(4), rooms(4));
    assert_ne!(rooms(4), rooms(5));
}
