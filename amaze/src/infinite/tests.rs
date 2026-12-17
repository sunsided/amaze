//! Tests of chunk-local infinite worlds.

use super::InfiniteMaze;
use crate::collections::{HashSet, VecDeque};
use crate::dungeon::DungeonGrid;
use crate::dungeon::pinwheel::{Edge, pinwheels};
use crate::grid_coord_2d::GridCoord2D;

/// Returns the number of floor tiles 4-connected to the first one.
fn reach(grid: &DungeonGrid, width: usize, height: usize) -> usize {
    let start = grid.floor_iter().next().expect("some floor");
    let mut seen = HashSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some(at) = queue.pop_front() {
        for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
            let (Some(x), Some(y)) = (at.x.checked_add_signed(dx), at.y.checked_add_signed(dy))
            else {
                continue;
            };
            let next = GridCoord2D::new(x, y);
            if x < width && y < height && grid.is_floor(next) && seen.insert(next) {
                queue.push_back(next);
            }
        }
    }

    seen.len()
}

#[test]
fn chunks_join_into_one_region() {
    let world = InfiniteMaze::new(3).with_chunk_cells(5);
    // Three by three chunks starting at a negative corner, cut so the last doors stay in.
    let grid = world.window(-10, -20, 30, 30);

    assert_eq!(reach(&grid, 30, 30), grid.floor_count());
}

#[test]
fn windows_agree_wherever_they_overlap() {
    let world = InfiniteMaze::new(9);
    let a = world.window(-7, 5, 40, 30);
    let b = world.window(-2, 9, 40, 30);
    for y in 0..26 {
        for x in 0..35 {
            assert_eq!(
                a.is_floor(GridCoord2D::new(x + 5, y + 4)),
                b.is_floor(GridCoord2D::new(x, y)),
                "({x}, {y})"
            );
        }
    }
}

#[test]
fn chunks_are_perfect_mazes_with_two_doors() {
    let world = InfiniteMaze::new(1).with_chunk_cells(6);
    for (cx, cy) in [(0, 0), (-3, 8), (i64::MAX, i64::MIN)] {
        // 36 cells, 35 tree passages and the east and south doors.
        assert_eq!(world.chunk(cx, cy).floor_count(), 36 + 35 + 2);
    }

    assert_ne!(world.chunk(0, 0), world.chunk(1, 0));
}

/// No crossing in the world is a pinwheel, also across chunk borders, for every chunk size.
#[test]
fn crossings_never_look_like_pinwheels() {
    for cells in [2, 3, 5, 8, 20, 50] {
        for seed in 0..10 {
            let world = InfiniteMaze::new(seed).with_chunk_cells(cells);
            let window = world.window(-40, -40, 120, 120);
            // The window's edge cuts corridors off, so crossings near it are not judged.
            let inside = |v: usize| (10..110).contains(&v);
            let found: Vec<GridCoord2D> = pinwheels(&window, Edge::Closed)
                .into_iter()
                .filter(|centre| inside(centre.x) && inside(centre.y))
                .collect();

            assert_eq!(found, [], "{cells} cells, seed {seed}");
        }
    }
}
