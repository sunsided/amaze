//! Tests of prefabs.

use super::{Prefab, PrefabError, decorate};
use crate::dungeon::{BspDungeon, DungeonGenerationStep, TileType};

#[test]
fn parsing_pads_short_lines_and_rejects_junk() {
    let prefab: Prefab = "#.\n~".parse().unwrap();

    assert_eq!((prefab.width(), prefab.height()), (2, 2));
    assert_eq!(prefab.tile(1, 0), Some(TileType::Floor));
    assert_eq!(prefab.tile(0, 1), Some(TileType::Water));
    assert_eq!(prefab.tile(1, 1), None);
    assert_eq!("#x".parse::<Prefab>(), Err(PrefabError::Tile('x')));
    assert_eq!("? \n ?".parse::<Prefab>(), Err(PrefabError::Empty));
}

#[test]
fn rotations_and_mirrors() {
    let l: Prefab = "#.\n#.\n##".parse().unwrap();
    let turned = l.rotated();

    assert_eq!((turned.width(), turned.height()), (3, 2));
    assert_eq!(turned.tile(0, 0), Some(TileType::Wall));
    assert_eq!(turned.tile(0, 1), Some(TileType::Wall));
    assert_eq!(turned.tile(2, 1), Some(TileType::Floor));
    assert_eq!(l.rotated().rotated().rotated().rotated(), l);
    assert_eq!(l.mirrored().mirrored(), l);
    assert_eq!(l.variants().len(), 8);
    assert_eq!("##\n##".parse::<Prefab>().unwrap().variants().len(), 1);
}

#[test]
fn decorating_keeps_every_floor_reachable() {
    let prefabs: Vec<Prefab> = ["#.#\n...\n#.#", "~~~\n~~~", "#?#\n?#?\n#?#", "#####"]
        .iter()
        .map(|s| s.parse().unwrap())
        .collect();
    for seed in 0..15 {
        let mut dungeon = BspDungeon::new(seed).generate(60, 40);
        let mut steps = Vec::new();
        let stamped = decorate(&mut dungeon, &prefabs, 8, seed, &mut steps);
        let exit = dungeon.exit().unwrap();

        assert!(stamped > 0, "seed {seed}");
        assert_eq!(dungeon.get(exit), Some(TileType::Floor));
        assert_eq!(
            dungeon.reachable_floors(exit).len(),
            dungeon.floor_count(),
            "seed {seed}"
        );
        assert!(steps.iter().all(|s| matches!(
            s,
            DungeonGenerationStep::PlaceWall { .. } | DungeonGenerationStep::PlaceWater { .. }
        )));
    }
}

#[test]
fn prefabs_that_do_not_fit_are_skipped() {
    let mut dungeon = BspDungeon::new(2).generate(30, 20);
    let huge: Prefab = ".".repeat(40).parse().unwrap();

    assert_eq!(decorate(&mut dungeon, &[huge], 3, 1, &mut ()), 0);
}

#[test]
fn same_seed_gives_same_decoration() {
    let prefabs = ["~~\n~~".parse::<Prefab>().unwrap()];
    let decorated = |seed| {
        let mut dungeon = BspDungeon::new(4).generate(50, 30);
        let mut steps = Vec::new();
        decorate(&mut dungeon, &prefabs, 4, seed, &mut steps);
        steps
    };

    assert_eq!(decorated(1), decorated(1));
    assert_ne!(decorated(1), decorated(2));
}

#[test]
fn far_away_spots_do_not_fit() {
    let dungeon = BspDungeon::new(1).generate(30, 20);
    let pool: Prefab = "~~\n~~".parse().unwrap();

    assert!(!pool.fits(
        &dungeon,
        crate::grid_coord_2d::GridCoord2D::new(usize::MAX - 1, 3)
    ));
    assert!(!pool.fits(&dungeon, crate::grid_coord_2d::GridCoord2D::new(29, 3)));
}
