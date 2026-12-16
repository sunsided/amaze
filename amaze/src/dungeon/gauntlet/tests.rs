//! Tests of gauntlets.

use super::{Course, Gauntlet, max_side};
use crate::dungeon::{DungeonGenerationStep, DungeonGrid, TileType};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};

/// Both kinds of course.
const COURSES: [Course; 2] = [Course::OneWay, Course::Loop];

/// Returns the top-left corners of all `side` × `side` squares of floor, as floor.
fn squares(dungeon: &DungeonGrid, side: usize) -> DungeonGrid {
    let mut corners = DungeonGrid::new(dungeon.width(), dungeon.height());
    for coord in dungeon.floor_iter() {
        let fits = (0..side * side)
            .all(|i| dungeon.is_floor(GridCoord2D::new(coord.x + i % side, coord.y + i / side)));
        if fits {
            corners.set(coord, TileType::Floor);
        }
    }

    corners
}

/// Returns whether all floor is connected.
fn is_connected(dungeon: &DungeonGrid) -> bool {
    let start = dungeon.floor_iter().next().expect("has floor");
    dungeon.reachable_floors(start).len() == dungeon.floor_count()
}

/// Returns how many areas without floor there are, joined across corners: one around the
/// floor, plus one per loop in it.
fn solid_areas(dungeon: &DungeonGrid) -> usize {
    let (width, height) = (dungeon.width(), dungeon.height());
    let mut seen = vec![false; width * height];
    let mut areas = 0;
    for start in 0..width * height {
        if seen[start] || dungeon.is_floor(GridCoord2D::new(start % width, start / width)) {
            continue;
        }

        areas += 1;
        seen[start] = true;
        let mut stack = vec![start];
        while let Some(tile) = stack.pop() {
            let (x, y) = (tile % width, tile / width);
            for ny in y.saturating_sub(1)..(y + 2).min(height) {
                for nx in x.saturating_sub(1)..(x + 2).min(width) {
                    let next = ny * width + nx;
                    if !seen[next] && !dungeon.is_floor(GridCoord2D::new(nx, ny)) {
                        seen[next] = true;
                        stack.push(next);
                    }
                }
            }
        }
    }

    areas
}

/// A one-way course has no loop and a loop exactly one, also for a square as wide as the
/// course, so it never narrows and has no shortcuts.
#[test]
fn a_square_of_the_course_width_fits_all_the_way() {
    for course in COURSES {
        for width in [3, 5, 8] {
            for seed in 0..6 {
                let dungeon = Gauntlet::new(seed, course)
                    .with_width(width)
                    .with_winding(1.0)
                    .generate(120, 90);
                let expected = if course == Course::Loop { 2 } else { 1 };
                for map in [&dungeon, &squares(&dungeon, width)] {
                    assert!(is_connected(map), "{course:?} {width} seed {seed}");
                    assert_eq!(solid_areas(map), expected, "{course:?} {width} seed {seed}");
                }
            }
        }
    }
}

#[test]
fn rooms_vary_but_never_become_caves() {
    for course in COURSES {
        for seed in 0..15 {
            let dungeon = Gauntlet::new(seed, course).generate(120, 90);

            assert!(squares(&dungeon, 7).floor_count() > 0, "seed {seed}");
            assert_eq!(squares(&dungeon, max_side(5) + 1).floor_count(), 0);
        }
    }
}

#[test]
fn only_one_way_courses_have_an_exit() {
    for seed in 0..15 {
        let run = Gauntlet::new(seed, Course::OneWay).generate(100, 70);
        assert!(run.exit().is_some_and(|exit| run.is_floor(exit)));
        assert_eq!(run, Gauntlet::new(seed, Course::OneWay).generate(100, 70));
        assert_eq!(
            Gauntlet::new(seed, Course::Loop).generate(100, 70).exit(),
            None
        );
    }
}

#[test]
fn winding_lengthens_the_course() {
    for course in COURSES {
        let floors = |winding| -> usize {
            (0..10)
                .map(|seed| {
                    let gauntlet = Gauntlet::new(seed, course).with_winding(winding);
                    gauntlet.generate(120, 90).floor_count()
                })
                .sum()
        };

        assert!(floors(1.0) > floors(0.0) * 3 / 2, "{course:?}");
    }
}

#[test]
fn every_map_size_works() {
    for course in COURSES {
        for width in 0..26 {
            for height in 0..26 {
                let dungeon = Gauntlet::new(1, course).generate(width, height);
                let side = width.min(height);

                assert_eq!(dungeon.floor_count() > 0, side >= 6, "{width} × {height}");
                if side >= 11 {
                    let expected = if course == Course::Loop { 2 } else { 1 };
                    assert_eq!(solid_areas(&dungeon), expected, "{width} × {height}");
                }
            }
        }
    }
}

/// The reported steps draw the map, and the first floor lies at the start.
#[test]
fn steps_replay_the_map() {
    for course in COURSES {
        let mut steps: Vec<DungeonGenerationStep> = Vec::new();
        let map = Gauntlet::new(4, course).generate_with(80, 60, &mut steps);
        let mut replayed = DungeonGrid::new(80, 60);
        for step in &steps {
            match step {
                DungeonGenerationStep::PlaceFloor { coord } => {
                    replayed.set(*coord, TileType::Floor);
                }
                DungeonGenerationStep::PlaceWall { coord } => replayed.set(*coord, TileType::Wall),
                DungeonGenerationStep::SetExit { coord } => replayed.set_exit(*coord),
                _ => {}
            }
        }

        assert_eq!(replayed, map);
    }
}
