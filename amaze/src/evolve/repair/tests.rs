//! Tests of evolutionary level repair.

use super::LevelRepair;
use crate::dungeon::{DungeonGrid, TileType};
use crate::grid_coord_2d::GridCoord2D;

/// Returns a map with floor in the given `rects` of `(x, y, width, height)`.
fn rooms(width: usize, height: usize, rects: &[(usize, usize, usize, usize)]) -> DungeonGrid {
    let mut grid = DungeonGrid::new(width, height);
    for &(x0, y0, w, h) in rects {
        for y in y0..y0 + h {
            for x in x0..x0 + w {
                grid.set(GridCoord2D::new(x, y), TileType::Floor);
            }
        }
    }

    grid
}

/// Returns the number of 4-connected floor regions of `grid`.
fn regions(grid: &DungeonGrid) -> usize {
    let floor = super::Floor::of(grid);

    floor.regions(&vec![false; floor.open.len()])
}

#[test]
fn a_far_speck_is_filled_rather_than_reached() {
    // A big hall and a one-tile speck 6 walls away: filling costs 1, tunnelling 6.
    let broken = rooms(30, 12, &[(1, 1, 12, 10), (20, 5, 1, 1)]);
    let repaired = LevelRepair::new(3).with_evaluations(1_000).repair(&broken);

    assert_eq!(repaired.edits, 1);
    assert_eq!(regions(&repaired.grid), 1);
    assert!(!repaired.grid.is_floor(GridCoord2D::new(20, 5)));
}

#[test]
fn big_rooms_are_joined_and_results_repeat() {
    let broken = rooms(40, 20, &[(1, 1, 10, 8), (20, 2, 8, 8), (5, 13, 25, 5)]);
    let repair = LevelRepair::new(5).with_evaluations(1_500);
    assert_eq!(regions(&broken), 3);
    let repaired = repair.repair(&broken);

    assert_eq!(regions(&repaired.grid), 1);
    assert!(repaired.grid.floor_count() >= broken.floor_count());
    assert_eq!(repaired, repair.repair(&broken));
}

#[test]
fn connected_and_empty_maps_are_left_alone() {
    let whole = rooms(20, 10, &[(1, 1, 18, 8)]);
    let empty = DungeonGrid::new(20, 10);

    assert_eq!(LevelRepair::new(1).repair(&whole).edits, 0);
    assert_eq!(LevelRepair::new(1).repair(&empty).grid, empty);
}

#[test]
fn no_evaluations_still_join_the_map() {
    let broken = rooms(20, 10, &[(1, 1, 4, 4), (10, 4, 4, 4)]);
    let repaired = LevelRepair::new(2).with_evaluations(0).repair(&broken);

    assert_eq!(regions(&repaired.grid), 1);
    assert!(repaired.edits > 0);
}
