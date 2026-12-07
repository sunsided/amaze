//! Tests of line of sight.

use super::{Isovists, field_of_view};
use crate::dungeon::{CaveDungeon, DungeonGrid, TileType};
use crate::grid_coord_2d::GridCoord2D;

/// Returns a dungeon whose floor is the given lines' `.` characters.
fn parse(lines: &[&str]) -> DungeonGrid {
    let mut dungeon = DungeonGrid::new(lines[0].len(), lines.len());
    for (y, line) in lines.iter().enumerate() {
        for (x, c) in line.chars().enumerate() {
            match c {
                '.' => dungeon.set(GridCoord2D::new(x, y), TileType::Floor),
                '~' => dungeon.set(GridCoord2D::new(x, y), TileType::Water),
                _ => {}
            }
        }
    }

    dungeon
}

#[test]
fn sight_between_floors_is_symmetric() {
    for seed in 0..3 {
        let dungeon = CaveDungeon::new(seed).generate(30, 20);
        let floors: Vec<GridCoord2D> = dungeon.floor_iter().collect();
        let views: Vec<Vec<bool>> = floors
            .iter()
            .map(|&f| field_of_view(&dungeon, f, None))
            .collect();
        for (i, a) in floors.iter().enumerate() {
            for (j, b) in floors.iter().enumerate() {
                assert_eq!(
                    views[i][b.y * 30 + b.x],
                    views[j][a.y * 30 + a.x],
                    "seed {seed}: {a:?} {b:?}"
                );
            }
        }
    }
}

#[test]
fn water_is_seen_across() {
    let dungeon = parse(&["..~~..", "..~~..", "..~~.."]);
    let view = field_of_view(&dungeon, GridCoord2D::new(0, 1), None);

    assert!(view[6 + 5], "the far shore is visible across the lake");
    assert!(view[6 + 2], "the water itself is visible");
}

#[test]
fn walls_cast_shadows() {
    let dungeon = parse(&["#######", "#.....#", "#..#..#", "#.....#", "#######"]);
    let view = field_of_view(&dungeon, GridCoord2D::new(1, 2), None);
    let seen = |x: usize, y: usize| view[y * 7 + x];

    assert!(seen(2, 2));
    assert!(seen(3, 2), "the pillar itself is seen");
    assert!(
        !seen(4, 2) && !seen(5, 2),
        "the tiles behind the pillar are not"
    );
    assert!(seen(5, 1) && seen(5, 3));
}

#[test]
fn a_corridor_bend_hides_the_far_leg() {
    let dungeon = parse(&["#######", "#.....#", "#####.#", "#####.#", "#######"]);
    let view = field_of_view(&dungeon, GridCoord2D::new(1, 1), None);

    assert!(view[7 + 5], "the corner is in sight");
    assert!(!view[3 * 7 + 5], "the leg round the corner is not");
}

#[test]
fn the_radius_limits_sight() {
    let dungeon = parse(&["...........", "...........", "..........."]);
    let view = field_of_view(&dungeon, GridCoord2D::new(0, 1), Some(3));

    assert!(view[11 + 3]);
    assert!(!view[11 + 4]);
    assert!(
        field_of_view(&dungeon, GridCoord2D::new(20, 1), None)
            .iter()
            .all(|&v| !v)
    );
}

#[test]
fn isovists_find_open_halls_and_hide_spots() {
    let dungeon = parse(&[
        "##########",
        "#........#",
        "#........#",
        "#........#",
        "######.###",
        "######.###",
        "######.###",
        "##########",
    ]);
    let isovists = Isovists::measure(&dungeon, None);

    let size = |x, y| {
        isovists
            .sizes
            .iter()
            .find(|(t, _)| *t == GridCoord2D::new(x, y))
            .unwrap()
            .1
    };
    // The hall's 24 tiles plus the corridor's mouth; the corridor below it is hidden.
    assert_eq!(size(4, 2), 25);
    assert!(size(6, 6) < size(4, 2));
    // Straight above the corridor, a hall tile sees down all of it too.
    assert_eq!(isovists.max(), 27);
    assert_eq!(size(6, 1), 27);
    assert!(isovists.hide_spots(0.5).contains(&GridCoord2D::new(6, 6)));
    assert_eq!(Isovists::measure(&DungeonGrid::new(4, 4), None).mean(), 0.0);
}
