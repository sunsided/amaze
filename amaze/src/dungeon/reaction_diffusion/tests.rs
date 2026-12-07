//! Tests of reaction-diffusion labyrinths.

use super::ReactionDiffusion;
use crate::dungeon::DungeonGrid;
use crate::grid_coord_2d::GridCoord2D;
use std::collections::{HashSet, VecDeque};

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
fn stripes_make_a_connected_labyrinth() {
    let maze = ReactionDiffusion::new(3).with_steps(1_500).generate(36, 28);
    let floor = maze.floor_count();

    assert!((200..800).contains(&floor), "{floor} floor tiles");
    assert_eq!(reach(&maze), floor);
}

#[test]
fn same_seed_gives_same_map_and_small_maps_stay_solid() {
    let a = ReactionDiffusion::new(2).with_steps(400).generate(24, 20);

    assert_eq!(
        a,
        ReactionDiffusion::new(2).with_steps(400).generate(24, 20)
    );
    assert_eq!(ReactionDiffusion::new(2).generate(2, 9).floor_count(), 0);
}


