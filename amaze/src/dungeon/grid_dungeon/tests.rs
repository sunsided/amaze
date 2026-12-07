//! Tests of grid-based dungeons.

use super::GridDungeon;
use crate::dungeon::DungeonGenerationStep;
use crate::generators::{RecursiveBacktracker, Wilson};

#[test]
fn every_floor_is_reachable() {
    for seed in 0..30 {
        let dungeon = GridDungeon::new(seed, 6, 4, Wilson::new)
            .with_extra_links(2)
            .generate();
        let exit = dungeon.exit().expect("at least one room");

        assert_eq!(
            dungeon.reachable_floors(exit).len(),
            dungeon.floor_count(),
            "seed {seed}"
        );
    }
}

#[test]
fn rooms_stay_inside_their_macro_cells() {
    let mut steps = Vec::new();
    GridDungeon::new(3, 5, 5, RecursiveBacktracker::new)
        .with_cell_size(7)
        .with_room_chance(1.0)
        .generate_with(&mut steps);

    let rooms: Vec<_> = steps
        .iter()
        .filter_map(|step| match step {
            DungeonGenerationStep::PlaceRoom { rect } => Some(*rect),
            _ => None,
        })
        .collect();
    assert_eq!(rooms.len(), 25);
    for rect in rooms {
        assert_eq!(rect.left() / 7, rect.right() / 7);
        assert_eq!(rect.top() / 7, rect.bottom() / 7);
        assert!(rect.left() % 7 >= 1 && rect.right() % 7 <= 5);
        assert!(rect.top() % 7 >= 1 && rect.bottom() % 7 <= 5);
    }
}

#[test]
fn junction_only_layouts_vanish() {
    // Without rooms nothing is kept: every corridor ends in a junction dead end.
    let dungeon = GridDungeon::new(1, 4, 4, Wilson::new)
        .with_room_chance(0.0)
        .generate();

    assert_eq!(dungeon.floor_count(), 0);
    assert_eq!(dungeon.exit(), None);
}

#[test]
fn same_seed_gives_same_dungeon() {
    let tiles = |seed| {
        let mut floors: Vec<_> = GridDungeon::new(seed, 4, 3, Wilson::new)
            .generate()
            .floor_iter()
            .collect();
        floors.sort_unstable_by_key(|c| (c.y, c.x));
        floors
    };

    assert_eq!(tiles(2), tiles(2));
    assert_ne!(tiles(2), tiles(3));
}

#[test]
#[should_panic(expected = "the room chance must be a number")]
fn a_nan_room_chance_is_rejected() {
    let _ = GridDungeon::new(1, 3, 3, Wilson::new).with_room_chance(f64::NAN);
}
