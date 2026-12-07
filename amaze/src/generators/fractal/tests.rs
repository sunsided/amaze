//! Tests of fractal mazes.

use super::FractalMaze;
use crate::generators::{CellStep, RecursiveBacktracker, Wilson};
use crate::grid_coord_2d::GridCoord2D;
use crate::topology::{SquareTopology, Topology};

#[test]
fn every_level_is_perfect() {
    for (block, levels) in [(1, 3), (2, 4), (3, 3), (5, 2), (4, 1)] {
        let fractal = FractalMaze::new(9, block, levels, Wilson::new);
        let all = fractal.levels();

        assert_eq!(all.len(), levels);
        for (index, level) in all.iter().enumerate() {
            assert_eq!(
                level.topology().width(),
                block.pow(u32::try_from(index + 1).unwrap())
            );
            assert!(level.is_perfect(), "level {index} of {block}^{levels}");
        }
    }
}

#[test]
fn coarse_passages_become_one_passage_between_blocks() {
    let all = FractalMaze::new(3, 4, 2, RecursiveBacktracker::new).levels();
    let (coarse, fine) = (&all[0], &all[1]);

    for cell in coarse.topology().cells() {
        let coord = coarse.topology().coord(cell);
        let crossings = (0..4)
            .map(|offset| {
                let x = coord.x * 4 + 3;
                let y = coord.y * 4 + offset;
                fine.topology().cell_at(GridCoord2D::new(x, y)).unwrap()
            })
            .filter(|&c| fine.is_open(c, SquareTopology::EAST))
            .count();

        assert_eq!(
            crossings,
            usize::from(coarse.is_open(cell, SquareTopology::EAST))
        );
    }
}

#[test]
fn same_seed_gives_same_fractal() {
    let make = |seed| FractalMaze::new(seed, 3, 3, Wilson::new).generate();

    assert_eq!(make(4), make(4));
    assert_ne!(make(4), make(5));
}

#[test]
fn steps_replay_the_finest_level() {
    let fractal = FractalMaze::new(2, 3, 3, Wilson::new);
    let mut steps = Vec::new();
    let maze = fractal.generate_with(&mut steps);

    let carves = steps
        .iter()
        .filter(|s| matches!(s, CellStep::Carve { .. }))
        .count();
    assert_eq!(carves, maze.passage_count());
    assert_eq!(steps.last(), Some(&CellStep::Complete));
    for step in &steps {
        if let CellStep::Carve { from, to } = *step {
            let slot = maze.topology().slot_towards(from, to).expect("adjacent");
            assert!(maze.is_open(from, slot));
        }
    }
}
