//! Tests of tunneler dungeons.

use super::Tunnelers;
use crate::dungeon::DungeonGenerationStep;
use crate::grid_coord_2d::GetCoordinateBounds2D;

#[test]
fn every_floor_is_reachable_and_inside() {
    for seed in 0..30 {
        let dungeon = Tunnelers::new(seed).generate(90, 60);
        let exit = dungeon.exit().unwrap();

        assert!(
            dungeon.floor_count() > 150,
            "seed {seed}: {}",
            dungeon.floor_count()
        );
        assert_eq!(
            dungeon.reachable_floors(exit).len(),
            dungeon.floor_count(),
            "seed {seed}"
        );
        for coord in dungeon.floor_iter() {
            assert!(
                coord.x > 0
                    && coord.y > 0
                    && coord.x + 1 < dungeon.width()
                    && coord.y + 1 < dungeon.height()
            );
        }
    }
}

#[test]
fn the_floor_share_caps_digging() {
    let dungeon = Tunnelers::new(2)
        .with_lifetime(100_000)
        .with_floor_share(0.2)
        .generate(60, 40);

    // The last step may overshoot by one corridor cross-section and one room.
    assert!(dungeon.floor_count() <= 480 + 3 + 48);
}

#[test]
fn a_zero_lifetime_digs_one_step() {
    let dungeon = Tunnelers::new(1).with_lifetime(0).generate(30, 20);

    assert_eq!(
        dungeon.reachable_floors(dungeon.exit().unwrap()).len(),
        dungeon.floor_count()
    );
    assert!(dungeon.floor_count() <= 3 + 48);
}

#[test]
fn rooms_are_reported() {
    let mut steps = Vec::new();
    Tunnelers::new(3)
        .with_chances(0.05, 0.05, 0.3)
        .generate_with(80, 50, &mut steps);

    assert!(
        steps
            .iter()
            .any(|s| matches!(s, DungeonGenerationStep::PlaceRoom { .. }))
    );
    assert_eq!(steps.last(), Some(&DungeonGenerationStep::Complete));
}

#[test]
fn tiny_maps_stay_empty() {
    assert_eq!(Tunnelers::new(1).generate(5, 5).floor_count(), 0);
}

#[test]
fn same_seed_gives_same_dungeon() {
    let tiles = |seed| {
        let mut floors: Vec<_> = Tunnelers::new(seed).generate(60, 40).floor_iter().collect();
        floors.sort_unstable_by_key(|c| (c.y, c.x));
        floors
    };

    assert_eq!(tiles(7), tiles(7));
    assert_ne!(tiles(7), tiles(8));
}
