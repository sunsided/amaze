//! Tests of floor distances.

use crate::dungeon::{Aggregation, DiffusionLimitedAggregation, DungeonGrid, TileType};
use crate::grid_coord_2d::GridCoord2D;

/// Returns a dungeon whose floor is the given lines' `.` characters.
fn parse(lines: &[&str]) -> DungeonGrid {
    let mut dungeon = DungeonGrid::new(lines[0].len(), lines.len());
    for (y, line) in lines.iter().enumerate() {
        for (x, c) in line.chars().enumerate() {
            if c == '.' {
                dungeon.set(GridCoord2D::new(x, y), TileType::Floor);
            }
        }
    }

    dungeon
}

#[test]
fn distances_grow_by_one_per_step_from_the_nearest_source() {
    let dungeon = DiffusionLimitedAggregation::new(2, Aggregation::WalkInwards).generate(40, 30);
    let exit = dungeon.exit().unwrap();
    let sources = [exit, GridCoord2D::new(20, 15)];
    let map = dungeon.floor_distances(sources);
    assert!(sources.iter().all(|&s| dungeon.is_floor(s)));

    for coord in dungeon.floor_iter() {
        let here = map[coord.y * 40 + coord.x].unwrap();
        let neighbours: Vec<usize> = dungeon
            .floor_neighbours(coord)
            .map(|n| map[n.y * 40 + n.x].unwrap())
            .collect();
        if sources.contains(&coord) {
            assert_eq!(here, 0);
        } else {
            assert_eq!(
                neighbours.iter().min().map(|d| d + 1),
                Some(here),
                "{coord:?}"
            );
        }
    }

    // DLA caves are 4-connected, so every floor tile is reached and has a floor neighbour.
    let reached = map.iter().filter(|d| d.is_some()).count();
    assert_eq!(reached, dungeon.floor_count());
}

#[test]
fn walls_and_unreached_floor_have_no_distance() {
    let dungeon = parse(&["..#..", "#####"]);
    let map = dungeon.floor_distances([GridCoord2D::new(0, 0), GridCoord2D::new(2, 0)]);

    assert_eq!(&map[..5], &[Some(0), Some(1), None, None, None]);
    assert!(map[5..].iter().all(Option::is_none));
}

#[test]
fn the_diameter_spans_the_longest_corridor() {
    let dungeon = parse(&[
        "#########",
        "#.....#.#",
        "###.###.#",
        "###.....#",
        "#########",
    ]);
    let (a, b, length) = dungeon.floor_diameter(GridCoord2D::new(3, 2)).unwrap();

    assert_eq!(
        (a, b, length),
        (GridCoord2D::new(7, 1), GridCoord2D::new(1, 1), 10)
    );
    assert_eq!(dungeon.floor_diameter(GridCoord2D::new(0, 0)), None);
}
