//! Tests of the post-processing passes.

use super::{LoopRule, add_loops, braid, dead_ends, sparsify};
use crate::generators::{MazeGenerator, RecursiveBacktracker, Wilson};
use crate::topology::{HexTopology, PassageGrid, SquareTopology, Topology, WeaveTopology};

/// Returns the number of cells of `grid` without any open passage.
fn solid<T: Topology>(grid: &PassageGrid<T>) -> usize {
    grid.topology()
        .cells()
        .filter(|&cell| grid.degree(cell) == 0)
        .count()
}

#[test]
fn full_braiding_removes_every_dead_end() {
    let mut maze = Wilson::new(3).generate(HexTopology::new(15, 15));
    let report = braid(&mut maze, 1.0, 1);

    assert!(report.before > 0);
    assert_eq!(report.after, 0);
    assert!(maze.is_connected());
}

#[test]
fn partial_braiding_keeps_some_dead_ends() {
    let mut maze = Wilson::new(3).generate(SquareTopology::new(20, 20));
    let report = braid(&mut maze, 0.5, 1);

    assert!(report.after > 0 && report.after < report.before / 2 + report.before / 4);
}

#[test]
fn braiding_respects_weave_tunnels() {
    let mut maze = Wilson::new(5).generate(WeaveTopology::new(9, 9));
    braid(&mut maze, 1.0, 2);

    for cell in maze.topology().cells() {
        for slot in 0..maze.topology().slot_count(cell) {
            if maze.is_open(cell, slot) {
                maze.set_slot(cell, slot, false);
                assert!(
                    maze.can_open(cell, slot),
                    "passage {cell}:{slot} breaks a tunnel"
                );
                maze.set_slot(cell, slot, true);
            }
        }
    }
}

#[test]
fn sparsify_reaches_the_target_and_stays_a_tree() {
    let mut maze = RecursiveBacktracker::new(4).generate(SquareTopology::new(16, 16));
    let filled = sparsify(&mut maze, 0.4, 9);
    let open: Vec<_> = maze
        .topology()
        .cells()
        .filter(|&c| maze.degree(c) > 0)
        .collect();

    assert!(solid(&maze) >= 102 && solid(&maze) <= 104);
    assert_eq!(filled, solid(&maze));
    assert_eq!(
        maze.passage_count(),
        open.len() - 1,
        "the open cells form a tree"
    );
    assert!(
        maze.distances(open[0])
            .iter()
            .enumerate()
            .all(|(c, d)| d.is_some() == open.contains(&c))
    );
}

#[test]
fn sparsify_stops_without_dead_ends() {
    let mut maze = Wilson::new(1).generate(SquareTopology::new(6, 6));
    braid(&mut maze, 1.0, 1);

    assert_eq!(sparsify(&mut maze, 0.9, 1), 0);
}

#[test]
fn shortcut_loops_skip_nearby_walls() {
    let mut maze = Wilson::new(8).generate(SquareTopology::new(20, 20));
    let mut opened = 0;
    for seed in 0..10 {
        let before = maze.clone();
        opened += add_loops(&mut maze, 1, LoopRule::Shortcut { min_detour: 20 }, seed);

        for cell in maze.topology().cells() {
            for next in maze.open_neighbours(cell).filter(|&n| cell < n) {
                let slot = maze.topology().slot_towards(cell, next).unwrap();
                if !before.is_open(cell, slot) {
                    let detour = before.distances(cell)[next].unwrap();
                    assert!(detour > 20, "loop {cell}-{next} saves only {detour}");
                }
            }
        }
    }

    assert!(opened >= 5, "only {opened} shortcuts");
}

#[test]
fn random_loops_open_the_requested_count() {
    let mut maze = Wilson::new(8).generate(SquareTopology::new(10, 10));
    assert_eq!(add_loops(&mut maze, 7, LoopRule::Random, 4), 7);
    assert_eq!(maze.passage_count(), 99 + 7);
    assert!(
        dead_ends(&maze).len()
            <= dead_ends(&Wilson::new(8).generate(SquareTopology::new(10, 10))).len()
    );
}

#[test]
fn passes_are_deterministic() {
    let run = |seed| {
        let mut maze = Wilson::new(1).generate(SquareTopology::new(12, 12));
        braid(&mut maze, 0.5, seed);
        sparsify(&mut maze, 0.2, seed);
        add_loops(&mut maze, 3, LoopRule::Random, seed);
        maze
    };

    assert_eq!(run(5), run(5));
    assert_ne!(run(5), run(6));
}

#[test]
fn sparsify_keeps_corridors_over_weave_tunnels() {
    for seed in 0..10 {
        let mut maze = Wilson::new(seed).generate(WeaveTopology::new(9, 9));
        sparsify(&mut maze, 0.95, seed);

        for cell in maze.topology().cells() {
            for tunnel in (4..8).filter(|&slot| maze.is_open(cell, slot)) {
                let middle = maze.topology().tunnelled_cell(cell, tunnel).unwrap();
                let across = [(tunnel + 1) % 4, (tunnel + 3) % 4];
                assert!(
                    across.iter().all(|&side| maze.is_open(middle, side)),
                    "seed {seed}: corridor over {middle} closed"
                );
            }
        }
    }
}
