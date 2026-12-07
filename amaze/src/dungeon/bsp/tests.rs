//! Tests of BSP dungeons.

use super::BspDungeon;
use crate::dungeon::rooms_and_mazes::flood;
use crate::dungeon::{DungeonGenerationStep, TileType};
use crate::grid_rect::GridRect;

#[test]
fn every_floor_is_reachable_and_rooms_do_not_overlap() {
    for seed in 0..30 {
        let mut steps = Vec::new();
        let dungeon = BspDungeon::new(seed).generate_with(70, 45, &mut steps);
        let rooms: Vec<GridRect> = steps
            .iter()
            .filter_map(|step| match step {
                DungeonGenerationStep::PlaceRoom { rect } => Some(*rect),
                _ => None,
            })
            .collect();

        assert!(rooms.len() >= 4, "seed {seed}");
        assert_eq!(
            flood(&dungeon, dungeon.exit().unwrap()).len(),
            dungeon.floor_count()
        );
        for (i, a) in rooms.iter().enumerate() {
            assert!(
                rooms[i + 1..].iter().all(|b| !a.collides(b)),
                "rooms touch, seed {seed}"
            );
        }
    }
}

#[test]
fn small_maps_give_one_room_or_none() {
    assert_eq!(BspDungeon::new(1).generate(2, 2).floor_count(), 0);

    let dungeon = BspDungeon::new(1).generate(12, 12);
    assert!(dungeon.floor_count() >= 9);
    assert_eq!(
        flood(&dungeon, dungeon.exit().unwrap()).len(),
        dungeon.floor_count()
    );
}

#[test]
fn floors_are_sealed_and_corridors_have_no_stubs() {
    let dungeon = BspDungeon::new(4).generate(50, 50);
    for coord in dungeon.floor_iter() {
        let floors = dungeon
            .neighbour_mask4(coord, |t| t == Some(TileType::Floor))
            .count_ones();
        assert!(floors >= 2, "stub at {coord:?}");
        assert_eq!(
            dungeon.neighbour_mask8(coord, |t| t.is_none_or(|t| t == TileType::Empty)),
            0,
            "unsealed floor at {coord:?}"
        );
    }
}

#[test]
fn same_seed_gives_same_dungeon() {
    let tiles = |seed| {
        let dungeon = BspDungeon::new(seed).generate(40, 30);
        let mut floors: Vec<_> = dungeon.floor_iter().collect();
        floors.sort_unstable_by_key(|c| (c.y, c.x));
        (floors, dungeon.exit())
    };

    assert_eq!(tiles(6), tiles(6));
    assert_ne!(tiles(6), tiles(7));
}

#[test]
fn replaying_the_steps_rebuilds_the_floors() {
    let mut steps = Vec::new();
    let dungeon = BspDungeon::new(5).generate_with(60, 40, &mut steps);
    let mut floors = std::collections::HashSet::new();
    for step in &steps {
        match *step {
            crate::dungeon::DungeonGenerationStep::PlaceRoom { rect } => {
                floors.extend(rect.coords())
            }
            crate::dungeon::DungeonGenerationStep::PlaceFloor { coord } => {
                floors.insert(coord);
            }
            _ => {}
        }
    }

    assert_eq!(floors, dungeon.floor_iter().collect());
}
