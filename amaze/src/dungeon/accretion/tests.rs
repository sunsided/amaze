//! Tests of room accretion dungeons.

use super::{RoomAccretion, RoomShape};
use crate::dungeon::{DungeonGenerationStep, TileType};
use crate::grid_coord_2d::GetCoordinateBounds2D;
use rand::SeedableRng;
use rand::rngs::StdRng;

#[test]
fn shapes_are_non_empty_and_start_at_the_origin() {
    let mut rng = StdRng::seed_from_u64(1);
    for _ in 0..50 {
        for shape in RoomShape::ALL {
            let tiles = shape.tiles(&mut rng);
            assert_ne!(tiles.len(), 0, "{shape:?}");
            assert_eq!(tiles.iter().map(|t| t.x).min(), Some(0), "{shape:?}");
            assert_eq!(tiles.iter().map(|t| t.y).min(), Some(0), "{shape:?}");
        }
    }
}

#[test]
fn every_floor_is_reachable_after_loops_and_lakes() {
    for seed in 0..20 {
        let dungeon = RoomAccretion::new(seed).with_lakes(4).generate(70, 45);
        let exit = dungeon.exit().unwrap();

        assert!(
            dungeon.floor_count() > 200,
            "seed {seed} grew only {}",
            dungeon.floor_count()
        );
        assert_eq!(
            dungeon.reachable_floors(exit).len(),
            dungeon.floor_count(),
            "seed {seed}"
        );
    }
}

#[test]
fn floors_never_touch_the_border() {
    let dungeon = RoomAccretion::new(2).generate(40, 30);
    for coord in dungeon.floor_iter() {
        assert!(
            coord.x > 0
                && coord.y > 0
                && coord.x + 1 < dungeon.width()
                && coord.y + 1 < dungeon.height()
        );
    }
}

#[test]
fn lakes_report_water_steps() {
    let mut steps = Vec::new();
    let dungeon = RoomAccretion::new(11)
        .with_lakes(6)
        .generate_with(80, 50, &mut steps);
    let water = steps
        .iter()
        .filter(|s| matches!(s, DungeonGenerationStep::PlaceWater { .. }))
        .count();
    let tiles = (0..dungeon.height())
        .flat_map(|y| (0..dungeon.width()).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            dungeon.get(crate::grid_coord_2d::GridCoord2D::new(x, y)) == Some(TileType::Water)
        })
        .count();

    assert_eq!(water, tiles);
    assert_eq!(steps.last(), Some(&DungeonGenerationStep::Complete));
}

#[test]
fn tiny_maps_stay_empty() {
    let dungeon = RoomAccretion::new(1).generate(4, 4);

    assert_eq!(dungeon.floor_count(), 0);
    assert_eq!(dungeon.exit(), None);
}

#[test]
fn same_seed_gives_same_dungeon() {
    let tiles = |seed| {
        let mut floors: Vec<_> = RoomAccretion::new(seed)
            .generate(50, 35)
            .floor_iter()
            .collect();
        floors.sort_unstable_by_key(|c| (c.y, c.x));
        floors
    };

    assert_eq!(tiles(5), tiles(5));
    assert_ne!(tiles(5), tiles(6));
}
