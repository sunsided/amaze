//! Tests of cathedral levels.

use super::{Cathedral, FixUp};
use crate::dungeon::{DungeonGenerationStep, TileType};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use crate::grid_rect::GridRect;

#[test]
fn every_floor_is_reachable_with_any_fix_ups() {
    for fix_ups in [
        &[][..],
        &[FixUp::Pillars],
        &[FixUp::FillNooks],
        &[FixUp::Pillars, FixUp::FillNooks],
    ] {
        for seed in 0..20 {
            let dungeon = Cathedral::new(seed).with_fix_ups(fix_ups).generate(80, 60);
            let exit = dungeon.exit().unwrap();

            assert!(
                dungeon.floor_count() > 150,
                "seed {seed}: {}",
                dungeon.floor_count()
            );
            assert_eq!(
                dungeon.reachable_floors(exit).len(),
                dungeon.floor_count(),
                "seed {seed} {fix_ups:?}"
            );
        }
    }
}

#[test]
fn rooms_never_overlap_or_touch() {
    for seed in 0..20 {
        let mut steps = Vec::new();
        Cathedral::new(seed)
            .with_fix_ups(&[])
            .generate_with(80, 60, &mut steps);
        let rooms: Vec<GridRect> = steps
            .iter()
            .filter_map(|s| {
                if let DungeonGenerationStep::PlaceRoom { rect } = s {
                    Some(*rect)
                } else {
                    None
                }
            })
            .collect();

        assert!(rooms.len() >= 4, "seed {seed}");
        for (i, a) in rooms.iter().enumerate() {
            let grown = GridRect::new(
                GridCoord2D::new(a.origin.x - 1, a.origin.y - 1),
                a.width + 2,
                a.height + 2,
            );
            for b in &rooms[i + 1..] {
                assert!(
                    !b.coords().any(|c| grown.contains(c)),
                    "seed {seed}: {a:?} touches {b:?}"
                );
            }
        }
    }
}

#[test]
fn pillars_stand_inside_large_rooms() {
    let pillars = |fix_ups: &[FixUp]| {
        let dungeon = Cathedral::new(3).with_fix_ups(fix_ups).generate(80, 60);
        (0..dungeon.height())
            .flat_map(|y| (0..dungeon.width()).map(move |x| GridCoord2D::new(x, y)))
            .filter(|&c| dungeon.get(c) == Some(TileType::Wall))
            .filter(|&c| dungeon.neighbour_mask8(c, |t| t == Some(TileType::Floor)) == 0xFF)
            .count()
    };

    assert_eq!(pillars(&[]), 0);
    assert!(pillars(&[FixUp::Pillars]) > 0);
}

#[test]
fn tiny_maps_stay_empty() {
    assert_eq!(Cathedral::new(1).generate(8, 8).floor_count(), 0);
}

#[test]
fn same_seed_gives_same_level() {
    let tiles = |seed| {
        let dungeon = Cathedral::new(seed).generate(70, 50);
        let mut floors: Vec<_> = dungeon.floor_iter().collect();
        floors.sort_unstable_by_key(|c| (c.y, c.x));
        (floors, dungeon.exit())
    };

    assert_eq!(tiles(5), tiles(5));
    assert_ne!(tiles(5), tiles(6));
}

#[test]
fn every_wall_is_reported_once() {
    let mut steps: Vec<DungeonGenerationStep> = Vec::new();
    let dungeon = Cathedral::new(5)
        .with_fix_ups(&[FixUp::Pillars])
        .generate_with(80, 60, &mut steps);
    let mut walls: Vec<GridCoord2D> = steps
        .iter()
        .filter_map(|step| match step {
            DungeonGenerationStep::PlaceWall { coord } => Some(*coord),
            _ => None,
        })
        .collect();

    let count = walls.len();
    let pillar = walls.iter().any(|&c| {
        dungeon
            .neighbour_mask4(c, |t| t == Some(TileType::Floor))
            .count_ones()
            == 4
    });
    assert!(pillar, "seed 5 raised no pillar, so nothing is tested");
    walls.sort_unstable_by_key(|c| (c.y, c.x));
    walls.dedup();
    let on_map = (0..dungeon.height())
        .flat_map(|y| (0..dungeon.width()).map(move |x| GridCoord2D::new(x, y)))
        .filter(|&c| dungeon.get(c) == Some(TileType::Wall))
        .count();

    assert_eq!(walls.len(), count);
    assert_eq!(count, on_map);
}
