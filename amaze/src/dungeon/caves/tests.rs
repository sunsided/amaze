//! Tests of cellular-automaton caves.

use super::{CaveDungeon, CaveRepair};
use crate::automaton::{CellularAutomaton, Rule};
use crate::grid_coord_2d::GetCoordinateBounds2D;
use crate::topology::HexTopology;

#[test]
fn both_repairs_leave_one_region_inside_the_border() {
    for repair in [CaveRepair::Connect, CaveRepair::KeepLargest] {
        for seed in 0..20 {
            let dungeon = CaveDungeon::new(seed).with_repair(repair).generate(60, 40);
            let exit = dungeon.exit().unwrap();

            assert!(
                dungeon.floor_count() > 200,
                "seed {seed} {repair:?}: {}",
                dungeon.floor_count()
            );
            assert_eq!(
                dungeon.reachable_floors(exit).len(),
                dungeon.floor_count(),
                "seed {seed} {repair:?}"
            );
            for coord in dungeon.floor_iter() {
                assert!(
                    coord.x > 1
                        && coord.y > 1
                        && coord.x + 2 < dungeon.width()
                        && coord.y + 2 < dungeon.height()
                );
            }
        }
    }
}

#[test]
fn tunnelling_keeps_more_floor_than_dropping_regions() {
    let floors = |repair| {
        CaveDungeon::new(7)
            .with_repair(repair)
            .generate(80, 50)
            .floor_count()
    };

    assert!(floors(CaveRepair::Connect) >= floors(CaveRepair::KeepLargest));
}

#[test]
fn keep_largest_works_on_hex_caves() {
    let mut automaton =
        CellularAutomaton::random(HexTopology::new(30, 20), Rule::FOUR_FIVE, 4, 0.45);
    automaton.run(5);
    automaton.keep_largest_open_region();

    assert!(automaton.open_region_count() <= 1);
}

#[test]
fn tiny_maps_stay_empty() {
    assert_eq!(CaveDungeon::new(1).generate(4, 4).floor_count(), 0);
}

#[test]
fn same_seed_gives_same_cave() {
    let tiles = |seed| {
        let dungeon = CaveDungeon::new(seed).generate(50, 30);
        let mut floors: Vec<_> = dungeon.floor_iter().collect();
        floors.sort_unstable_by_key(|c| (c.y, c.x));
        (floors, dungeon.exit())
    };

    assert_eq!(tiles(2), tiles(2));
    assert_ne!(tiles(2), tiles(3));
}
