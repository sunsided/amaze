//! Tests of drunkard's-walk caves.

use super::{DrunkardsWalk, Symmetry};
use crate::dungeon::{DungeonGenerationStep, TileType};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};

/// Returns the presets under test.
fn presets(seed: u64) -> [DrunkardsWalk; 5] {
    [
        DrunkardsWalk::new(seed),
        DrunkardsWalk::open_halls(seed),
        DrunkardsWalk::winding_passages(seed),
        DrunkardsWalk::fat_passages(seed),
        DrunkardsWalk::fearful_symmetry(seed),
    ]
}

#[test]
fn every_preset_is_connected_and_inside_the_border() {
    for seed in 0..10 {
        for walk in presets(seed) {
            let dungeon = walk.generate(60, 40);
            let exit = dungeon.exit().unwrap();

            assert!(
                dungeon.floor_count() > 500,
                "{walk:?}: {}",
                dungeon.floor_count()
            );
            assert_eq!(
                dungeon.reachable_floors(exit).len(),
                dungeon.floor_count(),
                "{walk:?}"
            );
            for c in dungeon.floor_iter() {
                assert!(
                    c.x > 0 && c.y > 0 && c.x + 1 < dungeon.width() && c.y + 1 < dungeon.height()
                );
            }
        }
    }
}

#[test]
fn full_symmetry_mirrors_the_cave() {
    let dungeon = DrunkardsWalk::fearful_symmetry(3).generate(61, 41);
    for c in dungeon.floor_iter() {
        let mirrored = GridCoord2D::new(60 - c.x, 40 - c.y);
        assert_eq!(dungeon.get(mirrored), Some(TileType::Floor), "{c:?}");
    }
}

#[test]
fn horizontal_symmetry_mirrors_left_to_right() {
    let dungeon = DrunkardsWalk::winding_passages(5)
        .with_symmetry(Symmetry::Horizontal)
        .generate(51, 31);
    for c in dungeon.floor_iter() {
        assert_eq!(
            dungeon.get(GridCoord2D::new(50 - c.x, c.y)),
            Some(TileType::Floor)
        );
    }
}

#[test]
fn steps_report_every_kept_floor_once() {
    let mut steps = Vec::new();
    let dungeon = DrunkardsWalk::fat_passages(2).generate_with(50, 30, &mut steps);
    let floors = steps
        .iter()
        .filter(|s| matches!(s, DungeonGenerationStep::PlaceFloor { .. }))
        .count();

    assert_eq!(floors, dungeon.floor_count());
}

#[test]
fn tiny_maps_stay_empty() {
    assert_eq!(DrunkardsWalk::new(1).generate(2, 2).floor_count(), 0);
}

#[test]
fn same_seed_gives_same_cave() {
    let tiles = |seed| {
        let dungeon = DrunkardsWalk::open_halls(seed).generate(50, 30);
        let mut floors: Vec<_> = dungeon.floor_iter().collect();
        floors.sort_unstable_by_key(|c| (c.y, c.x));
        (floors, dungeon.exit())
    };

    assert_eq!(tiles(8), tiles(8));
    assert_ne!(tiles(8), tiles(9));
}

#[test]
fn a_huge_brush_stays_inside_the_map() {
    let dungeon = DrunkardsWalk::new(1)
        .with_brush(usize::MAX)
        .generate(20, 12);

    assert_eq!(dungeon.floor_count(), 18 * 10);
}
