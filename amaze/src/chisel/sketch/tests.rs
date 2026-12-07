//! Tests of sketch-guided paths.

use super::{SketchError, SketchPath};

/// A winding sketch from the top-left to the bottom-right.
const WINDING: &str = "\
S###....
...#....
...####.
......#.
..#####.
..#.....
..#####G
";

/// Asserts that the road masks form one simple path from start to goal: neighbours agree,
/// the endpoints have one exit, every other road cell two.
fn assert_path(sketch: &SketchPath, masks: &[u8]) {
    let width = sketch.width();
    for (cell, &mask) in masks.iter().enumerate() {
        if cell % width + 1 < width {
            assert_eq!(mask >> 1 & 1, masks[cell + 1] >> 3 & 1, "east of {cell}");
        }

        if cell + width < masks.len() {
            assert_eq!(mask >> 2 & 1, masks[cell + width] & 1, "south of {cell}");
        }

        let exits = mask.count_ones();
        let expected = if cell == sketch.start() || cell == sketch.goal() {
            1
        } else if mask == 0 {
            0
        } else {
            2
        };
        assert_eq!(exits, expected, "cell {cell}");
    }
}

#[test]
fn paths_join_start_and_goal_inside_the_sketch() {
    let sketch = SketchPath::parse(WINDING, 4).unwrap();
    for seed in 0..5 {
        let masks = sketch.generate(seed).unwrap();
        assert_path(&sketch, &masks);

        let road_outside = masks
            .iter()
            .enumerate()
            .any(|(cell, &m)| m != 0 && !sketch.allowed[cell]);
        assert!(!road_outside, "seed {seed}");
    }
}

#[test]
fn a_unit_scale_follows_the_sketch_exactly() {
    let sketch = SketchPath::parse("S#.\n.#.\n.#G\n", 1).unwrap();
    let masks = sketch.generate(1).unwrap();

    assert_eq!(
        masks,
        vec![0b0010, 0b1100, 0, 0, 0b0101, 0, 0, 0b0011, 0b1000]
    );
}

#[test]
fn gaps_in_the_sketch_fail() {
    let sketch = SketchPath::parse("S#.#G\n", 3).unwrap();

    assert_eq!(sketch.generate(1), None);
}

#[test]
fn bad_sketches_are_rejected() {
    assert_eq!(SketchPath::parse("", 2), Err(SketchError::Shape));
    assert_eq!(SketchPath::parse("S#\n#\n", 2), Err(SketchError::Shape));
    assert_eq!(SketchPath::parse("S##\n", 2), Err(SketchError::Endpoints));
    assert_eq!(
        SketchPath::parse("S#G\nG..\n", 2),
        Err(SketchError::Endpoints)
    );
    assert_eq!(SketchPath::parse("S#G\n", 0), Err(SketchError::Scale));
}

#[test]
fn same_seed_gives_same_path() {
    let sketch = SketchPath::parse(WINDING, 3).unwrap();

    assert_eq!(sketch.generate(4), sketch.generate(4));
    assert_ne!(sketch.generate(4), sketch.generate(5));
}
