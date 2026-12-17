//! Tests of the pinwheel check.

use super::{Edge, break_pinwheels, pinwheels};
use crate::dungeon::{DungeonGrid, TileType};
use crate::grid_coord_2d::GridCoord2D;

/// Four bent corridors that lead nowhere else.
const PINWHEEL: [&str; 9] = [
    ".........",
    ".#..####.",
    ".#..#....",
    ".#..#....",
    ".#######.",
    "....#..#.",
    "....#..#.",
    ".####..#.",
    ".........",
];

/// Returns the first pinwheel of `dungeon`.
fn find_pinwheel(dungeon: &DungeonGrid) -> Option<GridCoord2D> {
    pinwheels(dungeon, Edge::Closed).first().copied()
}

/// Parses a map with `#` for floor.
fn parse(rows: &[String]) -> DungeonGrid {
    let mut dungeon = DungeonGrid::new(rows[0].len(), rows.len());
    for (y, row) in rows.iter().enumerate() {
        for (x, tile) in row.bytes().enumerate() {
            if tile == b'#' {
                dungeon.set(GridCoord2D::new(x, y), TileType::Floor);
            }
        }
    }

    dungeon
}

/// Returns `rows` as owned strings.
fn owned(rows: &[&str]) -> Vec<String> {
    rows.iter().map(ToString::to_string).collect()
}

/// Returns `rows` mirrored left to right.
fn mirrored(rows: &[String]) -> Vec<String> {
    rows.iter().map(|row| row.chars().rev().collect()).collect()
}

#[test]
fn pinwheels_of_both_hands_are_found_and_broken() {
    let rows = owned(&PINWHEEL);
    for rows in [mirrored(&rows), rows] {
        let mut dungeon = parse(&rows);
        assert_eq!(find_pinwheel(&dungeon), Some(GridCoord2D::new(4, 4)));

        break_pinwheels(&mut dungeon);
        assert_eq!(find_pinwheel(&dungeon), None);

        let start = dungeon.floor_iter().next().unwrap();
        let reached = dungeon.reachable_floors(start).len();
        assert_eq!(reached, dungeon.floor_count());
    }
}

/// When every arm leads to a place of its own, all of them stay and the crossing opens up.
#[test]
fn a_crossing_of_bridges_becomes_a_room() {
    let mut rows = vec![".".repeat(17); 17];
    let mut dig = |x: usize, y: usize, w: usize, h: usize| {
        for row in &mut rows[y..y + h] {
            row.replace_range(x..x + w, &"#".repeat(w));
        }
    };
    dig(8, 4, 1, 9);
    dig(4, 8, 9, 1);
    for (x, y, w, h) in [(8, 4, 5, 1), (12, 8, 1, 5), (4, 12, 5, 1), (4, 4, 1, 5)] {
        dig(x, y, w, h);
    }
    for (x, y) in [(13, 3), (11, 13), (1, 11), (3, 1)] {
        dig(x, y, 3, 3);
    }

    let before = parse(&rows);
    assert!(find_pinwheel(&before).is_some());

    let mut after = before.clone();
    break_pinwheels(&mut after);

    assert_eq!(find_pinwheel(&after), None);
    assert!(before.floor_iter().all(|tile| after.is_floor(tile)));
    assert!(after.is_floor(GridCoord2D::new(6, 6)));
}

#[test]
fn other_crossings_stay_as_they_are() {
    let straight = owned(&[
        "....#....",
        "....#....",
        "....#....",
        "#########",
        "....#....",
        "....#....",
    ]);
    let mut one_arm_turned = owned(&PINWHEEL);
    one_arm_turned[1] = ".####....".into();
    one_arm_turned[2] = "....#....".into();
    one_arm_turned[3] = "....#....".into();
    for rows in [straight, one_arm_turned] {
        let before = parse(&rows);
        let mut after = before.clone();
        break_pinwheels(&mut after);

        assert_eq!(before, after);
    }
}

/// A corridor cut off by the edge counts as an arm only when it may go on.
#[test]
fn arms_may_leave_through_an_open_edge() {
    let cut: Vec<String> = owned(&PINWHEEL)[3..].to_vec();
    let dungeon = parse(&cut);

    assert_eq!(pinwheels(&dungeon, Edge::Closed), Vec::<GridCoord2D>::new());
    assert_eq!(pinwheels(&dungeon, Edge::Open), [GridCoord2D::new(4, 1)]);
}
