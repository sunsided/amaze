//! Tests of Rooms and Mazes dungeons.

use super::RoomsAndMazes;
use crate::dungeon::pinwheel::{Edge, pinwheels};
use crate::dungeon::{DungeonGenerationStep, TileType};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};

/// Returns every floor tile of `dungeon`.
fn floors(dungeon: &crate::dungeon::DungeonGrid) -> Vec<GridCoord2D> {
    (0..dungeon.height())
        .flat_map(|y| (0..dungeon.width()).map(move |x| GridCoord2D::new(x, y)))
        .filter(|&c| dungeon.get(c) == Some(TileType::Floor))
        .collect()
}

#[test]
fn every_floor_is_reachable_from_the_exit() {
    for seed in 0..25 {
        let dungeon = RoomsAndMazes::new(seed).generate(25, 20);
        let all = floors(&dungeon);
        let exit = dungeon.exit().expect("rooms were placed");

        assert!(!all.is_empty());
        assert_eq!(
            dungeon.reachable_floors(exit).len(),
            all.len(),
            "seed {seed}"
        );
    }
}

#[test]
fn corridors_have_no_dead_ends() {
    let dungeon = RoomsAndMazes::new(3).generate(30, 20);
    for coord in floors(&dungeon) {
        let open = [(0, 1), (2, 1), (1, 0), (1, 2)]
            .into_iter()
            .filter(|&(dx, dy)| {
                let next = GridCoord2D::new(
                    (coord.x + dx).wrapping_sub(1),
                    (coord.y + dy).wrapping_sub(1),
                );
                dungeon.get(next) == Some(TileType::Floor)
            })
            .count();
        assert!(open >= 2, "dead end at {coord:?}");
    }
}

#[test]
fn floors_are_sealed_by_walls() {
    let dungeon = RoomsAndMazes::new(5).generate(20, 20);
    for coord in floors(&dungeon) {
        assert!(
            coord.x > 0
                && coord.y > 0
                && coord.x + 1 < dungeon.width()
                && coord.y + 1 < dungeon.height()
        );
    }

    assert!(
        (0..dungeon.width()).all(|x| dungeon.get(GridCoord2D::new(x, 0)) != Some(TileType::Floor))
    );
}

#[test]
fn same_seed_gives_same_dungeon() {
    let tiles = |seed| floors(&RoomsAndMazes::new(seed).generate(20, 15));

    assert_eq!(tiles(8), tiles(8));
    assert_ne!(tiles(8), tiles(9));
}

#[test]
fn steps_report_rooms_floors_walls_and_completion() {
    let mut steps = Vec::new();
    let dungeon = RoomsAndMazes::new(2).generate_with(20, 15, &mut steps);
    let count = |f: fn(&DungeonGenerationStep) -> bool| steps.iter().filter(|s| f(s)).count();

    assert!(count(|s| matches!(s, DungeonGenerationStep::PlaceRoom { .. })) > 0);
    assert_eq!(
        count(|s| matches!(s, DungeonGenerationStep::PlaceFloor { .. })),
        floors(&dungeon).len()
    );
    assert_eq!(steps.last(), Some(&DungeonGenerationStep::Complete));
}

#[test]
fn without_rooms_nothing_is_left() {
    let mut steps = Vec::new();
    let dungeon = RoomsAndMazes::new(1)
        .with_rooms(0, 3, 5)
        .generate_with(21, 15, &mut steps);

    assert_eq!(dungeon.floor_count(), 0);
    assert_eq!(dungeon.exit(), None);
    assert_eq!(steps, vec![crate::dungeon::DungeonGenerationStep::Complete]);
}

#[test]
fn crossings_never_look_like_pinwheels() {
    for seed in 0..60 {
        let dungeon = RoomsAndMazes::new(seed).generate(40, 30);
        assert!(pinwheels(&dungeon, Edge::Closed).is_empty(), "seed {seed}");

        let exit = dungeon.exit().expect("rooms were placed");
        assert_eq!(dungeon.reachable_floors(exit).len(), dungeon.floor_count());
    }
}
