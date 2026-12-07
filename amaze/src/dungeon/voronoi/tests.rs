//! Tests of Voronoi hives.

use super::{Distance, VoronoiHive};
use crate::dungeon::TileType;
use crate::grid_coord_2d::GetCoordinateBounds2D;

#[test]
fn every_metric_gives_a_connected_hive() {
    for distance in [
        Distance::Euclidean,
        Distance::Manhattan,
        Distance::Chebyshev,
    ] {
        for seed in 0..10 {
            let dungeon = VoronoiHive::new(seed)
                .with_distance(distance)
                .generate(60, 40);
            let exit = dungeon.exit().unwrap();

            assert!(
                dungeon.floor_count() > 1200,
                "{distance:?} seed {seed}: {}",
                dungeon.floor_count()
            );
            assert_eq!(
                dungeon.reachable_floors(exit).len(),
                dungeon.floor_count(),
                "{distance:?} seed {seed}"
            );
        }
    }
}

#[test]
fn walls_split_the_map_into_cells() {
    let dungeon = VoronoiHive::new(4).generate(60, 40);
    let walls = (0..dungeon.height())
        .flat_map(|y| {
            (0..dungeon.width()).map(move |x| crate::grid_coord_2d::GridCoord2D::new(x, y))
        })
        .filter(|&c| dungeon.get(c) == Some(TileType::Wall))
        .count();

    // Inner walls on top of the 196-tile border ring.
    assert!(walls > 196 + 200, "only {walls} walls");
}

#[test]
fn more_loops_open_more_doors() {
    let floors = |share| {
        VoronoiHive::new(2)
            .with_loop_share(share)
            .generate(60, 40)
            .floor_count()
    };

    assert!(floors(1.0) > floors(0.0));
}

#[test]
fn tiny_maps_stay_empty() {
    assert_eq!(VoronoiHive::new(1).generate(4, 4).floor_count(), 0);
    assert_eq!(
        VoronoiHive::new(1)
            .with_cells(0)
            .generate(40, 40)
            .floor_count(),
        0
    );
}

#[test]
fn same_seed_gives_same_hive() {
    let tiles = |seed| {
        let dungeon = VoronoiHive::new(seed).generate(50, 30);
        let mut floors: Vec<_> = dungeon.floor_iter().collect();
        floors.sort_unstable_by_key(|c| (c.y, c.x));
        (floors, dungeon.exit())
    };

    assert_eq!(tiles(6), tiles(6));
    assert_ne!(tiles(6), tiles(7));
}
