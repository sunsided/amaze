//! Tests of slot weights.

use super::SlotWeights;
use crate::generators::{
    GrowingTree, HuntAndKill, Kruskal, MazeGenerator, NewestCell, Prim, RecursiveBacktracker,
};
use crate::topology::{Layered, PassageGrid, SquareTopology, Topology};

/// Weights that tell the three directions apart: 1 east–west, 2 north–south, 3 layer.
const CLASSES: SlotWeights = SlotWeights {
    horizontal: 1,
    vertical: 2,
    layer: 3,
};

/// Builds a maze on `topology` with each weighted generator and `weights`.
fn mazes<T: Topology + Clone>(topology: &T, weights: SlotWeights) -> Vec<PassageGrid<T>> {
    vec![
        RecursiveBacktracker::new(5)
            .with_slot_weights(weights)
            .generate(topology.clone()),
        GrowingTree::new(5, NewestCell)
            .with_slot_weights(weights)
            .generate(topology.clone()),
        HuntAndKill::new(5)
            .with_slot_weights(weights)
            .generate(topology.clone()),
        Prim::new(5)
            .with_slot_weights(weights)
            .generate(topology.clone()),
        Kruskal::new(5)
            .with_slot_weights(weights)
            .generate(topology.clone()),
    ]
}

/// Counts the open passages of `maze` in direction class `class` (see [`CLASSES`]).
fn passages<T: Topology>(maze: &PassageGrid<T>, class: u32) -> usize {
    let topology = maze.topology();

    topology
        .cells()
        .flat_map(|a| maze.open_neighbours(a).map(move |b| (a, b)))
        .filter(|&(a, b)| a < b && CLASSES.weight(topology, a, b) == class)
        .count()
}

#[test]
fn equal_weights_change_nothing() {
    let square = SquareTopology::new(12, 9);
    let doubled = SlotWeights {
        horizontal: 2,
        vertical: 2,
        layer: 2,
    };

    assert_eq!(
        mazes(&square, SlotWeights::UNIFORM),
        mazes(&square, doubled)
    );
    assert_eq!(
        RecursiveBacktracker::new(5).generate(square),
        mazes(&square, SlotWeights::UNIFORM)[0]
    );
}

#[test]
fn a_zero_layer_weight_keeps_stairs_rare_and_mazes_perfect() {
    let tower = Layered::new(SquareTopology::new(8, 8), 3);
    let flat = SlotWeights {
        layer: 0,
        ..SlotWeights::UNIFORM
    };
    let uniform = mazes(&tower, SlotWeights::UNIFORM);
    for (i, maze) in mazes(&tower, flat).iter().enumerate() {
        let (stairs, before) = (passages(maze, 3), passages(&uniform[i], 3));

        assert!(maze.is_perfect(), "generator {i}");
        assert!(
            stairs >= 2 && stairs * 3 <= before,
            "generator {i}: {stairs} vs {before}"
        );
    }
}

#[test]
fn a_horizontal_bias_makes_rivers() {
    let square = SquareTopology::new(20, 20);
    let rivers = SlotWeights {
        horizontal: 8,
        ..SlotWeights::UNIFORM
    };
    for (i, maze) in mazes(&square, rivers).iter().enumerate() {
        let (east, south) = (passages(maze, 1), passages(maze, 2));

        assert!(maze.is_perfect(), "generator {i}");
        assert!(east > 2 * south, "generator {i}: {east} vs {south}");
    }
}
