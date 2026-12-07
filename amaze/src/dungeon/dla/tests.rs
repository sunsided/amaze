//! Tests of diffusion-limited aggregation caves.

use super::{Aggregation, DiffusionLimitedAggregation};
use crate::dungeon::{Symmetry, TileType};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};

/// Returns the generators under test.
fn generators(seed: u64) -> [DiffusionLimitedAggregation; 4] {
    [
        DiffusionLimitedAggregation::new(seed, Aggregation::WalkInwards),
        DiffusionLimitedAggregation::new(seed, Aggregation::WalkOutwards),
        DiffusionLimitedAggregation::new(seed, Aggregation::CentralAttractor),
        DiffusionLimitedAggregation::insectoid(seed),
    ]
}

#[test]
fn every_variant_grows_one_connected_cave_inside_the_border() {
    for seed in 0..8 {
        for dla in generators(seed) {
            let dungeon = dla.generate(50, 30);
            let exit = dungeon.exit().unwrap();

            assert!(
                dungeon.floor_count() > 250,
                "{dla:?}: {}",
                dungeon.floor_count()
            );
            assert_eq!(
                dungeon.reachable_floors(exit).len(),
                dungeon.floor_count(),
                "{dla:?}"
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
fn aggregation_branches_more_than_it_fills() {
    let dungeon = DiffusionLimitedAggregation::new(3, Aggregation::WalkInwards).generate(60, 40);
    let dead_ends = dungeon
        .floor_iter()
        .filter(|&c| {
            dungeon
                .neighbour_mask4(c, |t| t == Some(TileType::Floor))
                .count_ones()
                == 1
        })
        .count();

    assert!(
        dead_ends * 20 > dungeon.floor_count(),
        "only {dead_ends} tips"
    );
}

#[test]
fn insectoids_are_mirrored() {
    let dungeon = DiffusionLimitedAggregation::insectoid(2)
        .with_symmetry(Symmetry::Horizontal)
        .generate(51, 31);
    for c in dungeon.floor_iter() {
        assert_eq!(
            dungeon.get(GridCoord2D::new(50 - c.x, c.y)),
            Some(TileType::Floor),
            "{c:?}"
        );
    }
}

#[test]
fn tiny_maps_stay_empty() {
    assert_eq!(
        DiffusionLimitedAggregation::new(1, Aggregation::WalkInwards)
            .generate(4, 4)
            .floor_count(),
        0
    );
}

#[test]
fn same_seed_gives_same_cave() {
    let tiles = |seed| {
        let dungeon =
            DiffusionLimitedAggregation::new(seed, Aggregation::WalkOutwards).generate(40, 30);
        let mut floors: Vec<_> = dungeon.floor_iter().collect();
        floors.sort_unstable_by_key(|c| (c.y, c.x));
        (floors, dungeon.exit())
    };

    assert_eq!(tiles(1), tiles(1));
    assert_ne!(tiles(1), tiles(2));
}

#[test]
fn every_aggregation_reaches_its_floor_share() {
    let target = 48 * 28 / 4;
    for aggregation in [
        Aggregation::WalkInwards,
        Aggregation::WalkOutwards,
        Aggregation::CentralAttractor,
    ] {
        for seed in 0..5 {
            let floors = DiffusionLimitedAggregation::new(seed, aggregation)
                .generate(50, 30)
                .floor_count();

            assert!(
                floors >= target,
                "{aggregation:?} seed {seed}: {floors} of {target}"
            );
        }
    }
}
