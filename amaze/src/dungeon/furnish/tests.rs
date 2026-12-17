//! Tests of furnishing.

use super::graph::FloorGraph;
use super::{Entity, Furnisher, Placement};
use crate::collections::{HashMap, HashSet};
use crate::dungeon::{BspDungeon, DungeonGrid, RoomAccretion, TileType, Tunnelers};
use crate::grid_coord_2d::GridCoord2D;

/// Returns the dungeons the tests furnish.
fn dungeons() -> Vec<DungeonGrid> {
    (0..8)
        .flat_map(|seed| {
            [
                BspDungeon::new(seed).generate(60, 40),
                RoomAccretion::new(seed).generate(60, 40),
                Tunnelers::new(seed).generate(70, 45),
            ]
        })
        .collect()
}

/// Returns the floors reachable from `from` without stepping on `blocked`.
fn reach(
    dungeon: &DungeonGrid,
    from: GridCoord2D,
    blocked: &HashSet<GridCoord2D>,
) -> HashSet<GridCoord2D> {
    let mut seen = HashSet::from([from]);
    let mut stack = vec![from];
    while let Some(c) = stack.pop() {
        for (x, y) in [
            (c.x.wrapping_sub(1), c.y),
            (c.x + 1, c.y),
            (c.x, c.y.wrapping_sub(1)),
            (c.x, c.y + 1),
        ] {
            let next = GridCoord2D::new(x, y);
            if dungeon.get(next) == Some(TileType::Floor)
                && !blocked.contains(&next)
                && seen.insert(next)
            {
                stack.push(next);
            }
        }
    }

    seen
}

/// Returns the coordinate of the only placement of `entity`.
fn find(placements: &[Placement], entity: Entity) -> GridCoord2D {
    placements
        .iter()
        .find(|p| p.entity == entity)
        .unwrap()
        .coord
}

#[test]
fn every_dungeon_can_be_completed_and_locks_are_needed() {
    let mut total_locks = 0;
    for dungeon in dungeons() {
        let placements = Furnisher::new(1).with_locks(3).furnish(&dungeon);
        let (start, goal) = (
            find(&placements, Entity::Start),
            find(&placements, Entity::Goal),
        );
        let locks: HashMap<usize, GridCoord2D> = placements
            .iter()
            .filter_map(|p| {
                if let Entity::Lock(n) = p.entity {
                    Some((n, p.coord))
                } else {
                    None
                }
            })
            .collect();
        let keys: HashMap<usize, GridCoord2D> = placements
            .iter()
            .filter_map(|p| {
                if let Entity::Key(n) = p.entity {
                    Some((n, p.coord))
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(locks.len(), keys.len());
        total_locks += locks.len();

        let mut shut: HashSet<GridCoord2D> = locks.values().copied().collect();
        if !shut.is_empty() {
            assert!(
                !reach(&dungeon, start, &shut).contains(&goal),
                "the first lock must guard the goal"
            );
        }

        for number in 0..locks.len() {
            assert!(
                reach(&dungeon, start, &shut).contains(&keys[&number]),
                "key {number} out of reach"
            );
            shut.remove(&locks[&number]);
        }

        assert!(reach(&dungeon, start, &shut).contains(&goal));
    }

    assert!(total_locks >= 10, "only {total_locks} locks placed");
}

#[test]
fn placements_never_share_a_tile_and_rewards_sit_in_dead_ends() {
    for dungeon in dungeons() {
        let placements = Furnisher::new(2).with_rewards(4).furnish(&dungeon);
        let tiles: HashSet<GridCoord2D> = placements.iter().map(|p| p.coord).collect();

        assert_eq!(tiles.len(), placements.len());
        for p in placements.iter().filter(|p| p.entity == Entity::Reward) {
            assert_eq!(
                dungeon
                    .neighbour_mask4(p.coord, |t| t == Some(TileType::Floor))
                    .count_ones(),
                1
            );
        }
    }
}

#[test]
fn start_and_goal_are_a_longest_walk_apart() {
    let dungeon = BspDungeon::new(5).generate(60, 40);
    let placements = Furnisher::new(0).furnish(&dungeon);
    let graph = FloorGraph::around(&dungeon, dungeon.exit().unwrap());
    let open = vec![false; graph.tiles.len()];
    let index = |c| graph.tiles.iter().position(|&t| t == c).unwrap();
    let from_goal = graph
        .distances(&[index(find(&placements, Entity::Goal))], &open)
        .0;
    let from_start = graph
        .distances(&[index(find(&placements, Entity::Start))], &open)
        .0;

    assert_eq!(
        from_goal.iter().flatten().max(),
        from_start[index(find(&placements, Entity::Goal))].as_ref()
    );
}

#[test]
fn articulation_points_of_a_corridor() {
    let mut dungeon = DungeonGrid::new(7, 3);
    for x in 1..6 {
        dungeon.set(GridCoord2D::new(x, 1), TileType::Floor);
    }
    let graph = FloorGraph::around(&dungeon, GridCoord2D::new(1, 1));

    assert_eq!(
        graph.articulation_points(),
        vec![false, true, true, true, false]
    );
}

#[test]
fn empty_dungeons_get_nothing() {
    assert!(
        Furnisher::new(1)
            .furnish(&DungeonGrid::new(5, 5))
            .is_empty()
    );
}

#[test]
fn same_seed_gives_same_furniture() {
    let dungeon = Tunnelers::new(3).generate(70, 45);

    assert_eq!(
        Furnisher::new(4).furnish(&dungeon),
        Furnisher::new(4).furnish(&dungeon)
    );
    assert_ne!(
        Furnisher::new(4).furnish(&dungeon),
        Furnisher::new(5).furnish(&dungeon)
    );
}

#[test]
fn a_long_corridor_gets_every_lock_asked_for() {
    let mut dungeon = DungeonGrid::new(42, 3);
    for x in 1..41 {
        dungeon.set(GridCoord2D::new(x, 1), TileType::Floor);
    }

    for count in 1..=5 {
        let placements = Furnisher::new(1).with_locks(count).furnish(&dungeon);
        let locks = placements
            .iter()
            .filter(|p| matches!(p.entity, Entity::Lock(_)))
            .count();

        assert_eq!(locks, count);
    }
}
