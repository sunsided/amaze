//! Tests of noise caves.

use super::{NoiseCaves, NoiseKind};
use crate::dungeon::CaveRepair;
use crate::grid_coord_2d::GetCoordinateBounds2D;

/// Returns every kind of noise.
const KINDS: [NoiseKind; 3] = [
    NoiseKind::Perlin,
    NoiseKind::Simplex,
    NoiseKind::WorleyEdges,
];

#[test]
fn every_kind_gives_one_region_inside_the_border() {
    for kind in KINDS {
        for repair in [CaveRepair::Connect, CaveRepair::KeepLargest] {
            for seed in 0..6 {
                let dungeon = NoiseCaves::new(seed, kind)
                    .with_repair(repair)
                    .generate(60, 40);
                let exit = dungeon.exit().unwrap();

                // Worley cells are walled apart, so keeping the largest leaves one cell.
                let worley_cell =
                    kind == NoiseKind::WorleyEdges && repair == CaveRepair::KeepLargest;
                assert!(
                    dungeon.floor_count() > if worley_cell { 50 } else { 300 },
                    "{kind:?} {repair:?} seed {seed}: {}",
                    dungeon.floor_count()
                );
                assert_eq!(
                    dungeon.reachable_floors(exit).len(),
                    dungeon.floor_count(),
                    "{kind:?} {repair:?} seed {seed}"
                );
                for c in dungeon.floor_iter() {
                    assert!(
                        c.x > 0
                            && c.y > 0
                            && c.x + 1 < dungeon.width()
                            && c.y + 1 < dungeon.height()
                    );
                }
            }
        }
    }
}

#[test]
fn the_threshold_controls_how_open_the_cave_is() {
    let floors = |threshold| {
        NoiseCaves::new(3, NoiseKind::Perlin)
            .with_threshold(threshold)
            .with_repair(CaveRepair::Connect)
            .generate(60, 40)
            .floor_count()
    };

    assert!(floors(-0.3) > floors(0.0));
    assert!(floors(0.0) > floors(0.3));
}

#[test]
fn warping_changes_the_shape() {
    let floors = |warp| {
        let mut f: Vec<_> = NoiseCaves::new(5, NoiseKind::Simplex)
            .with_warp(warp)
            .generate(50, 30)
            .floor_iter()
            .collect();
        f.sort_unstable_by_key(|c| (c.y, c.x));
        f
    };

    assert_ne!(floors(0.0), floors(6.0));
}

#[test]
fn same_seed_gives_same_cave() {
    let tiles = |seed| {
        let dungeon = NoiseCaves::new(seed, NoiseKind::WorleyEdges).generate(40, 30);
        let mut floors: Vec<_> = dungeon.floor_iter().collect();
        floors.sort_unstable_by_key(|c| (c.y, c.x));
        (floors, dungeon.exit())
    };

    assert_eq!(tiles(4), tiles(4));
    assert_ne!(tiles(4), tiles(5));
}
