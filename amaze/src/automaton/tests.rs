//! Tests of the cellular automata.

use super::{CellularAutomaton, Rule, RuleError};
use crate::topology::{
    HexTopology, Masked, Square8Topology, SquareTopology, Topology, component_labels,
};

#[test]
fn rules_parse_and_print_in_b_s_notation() {
    assert_eq!("B3/S12345".parse(), Ok(Rule::MAZE));
    assert_eq!("s1234/b3".parse(), Ok(Rule::MAZECTRIC));
    assert_eq!(Rule::CAVE.to_string(), "B678/S345678");
    assert_eq!("B3".parse::<Rule>(), Err(RuleError::Format));
    assert_eq!("B3/B4".parse::<Rule>(), Err(RuleError::Format));
    assert_eq!("B3x/S1".parse::<Rule>(), Err(RuleError::Digit('x')));
}

#[test]
fn rules_decide_birth_and_survival() {
    assert!(Rule::MAZE.next(false, 3));
    assert!(!Rule::MAZE.next(false, 2));
    assert!(Rule::MAZE.next(true, 5));
    assert!(!Rule::MAZE.next(true, 6));
    assert!(!Rule::MAZE.next(true, 40));
}

#[test]
fn a_blinker_oscillates_under_life() {
    let life: Rule = "B3/S23".parse().unwrap();
    let mut automaton = CellularAutomaton::new(Square8Topology::new(5, 5), life);
    for cell in [11, 12, 13] {
        automaton.set_alive(cell, true);
    }

    assert_eq!(automaton.step(), [7, 11, 13, 17]);
    let alive: Vec<_> = (0..25).filter(|&c| automaton.is_alive(c)).collect();
    assert_eq!(alive, [7, 12, 17]);
}

#[test]
fn maze_rule_settles_and_connects() {
    let mut maze = CellularAutomaton::random(Square8Topology::new(30, 30), Rule::MAZE, 3, 0.3);
    let generations = maze.run(500);
    assert!(generations < 500, "the maze rule settles");

    maze.connect_open_regions();
    assert_eq!(maze.open_region_count(), 1);
    assert!(maze.alive().iter().any(|&a| a), "walls remain");
}

#[test]
fn same_seed_gives_same_automaton() {
    let run = |seed| {
        let mut maze = CellularAutomaton::random(HexTopology::new(20, 20), Rule::MAZE, seed, 0.4);
        maze.run(100);
        maze.connect_open_regions();
        maze.alive().to_vec()
    };

    assert_eq!(run(9), run(9));
    assert_ne!(run(9), run(10));
}

#[test]
fn regions_touching_at_a_corner_are_joined() {
    // Two open cells meeting only diagonally form two regions until a wall is carved.
    let mut automaton = CellularAutomaton::new(Square8Topology::new(2, 2), Rule::MAZE);
    automaton.set_alive(1, true);
    automaton.set_alive(2, true);
    assert_eq!(automaton.open_region_count(), 2);

    automaton.connect_open_regions();
    assert_eq!(automaton.open_region_count(), 1);
    assert_eq!(automaton.changed().len(), 1);
}

#[test]
fn connecting_carves_the_fewest_walls() {
    // Open columns 0 and 4, walls between: one row of three walls joins them.
    let mut automaton = CellularAutomaton::new(SquareTopology::new(5, 3), Rule::MAZE);
    for cell in automaton
        .topology()
        .cells()
        .filter(|c| !matches!(c % 5, 0 | 4))
    {
        automaton.set_alive(cell, true);
    }

    automaton.connect_open_regions();
    assert_eq!(automaton.open_region_count(), 1);
    assert_eq!(automaton.changed().len(), 3);
}

#[test]
fn each_part_of_a_split_grid_is_connected_on_its_own() {
    let topology = Masked::from_ascii("#####..#####\n#####..#####\n#####..#####\n#####..#####");
    let (parts, _) = component_labels(&topology);
    let mut cave = CellularAutomaton::random(topology, Rule::CAVE, 1, 0.45);
    cave.run(10);
    cave.connect_open_regions();

    let mut open_parts: Vec<usize> = (0..parts.len())
        .filter(|&cell| !cave.is_alive(cell))
        .map(|cell| parts[cell])
        .collect();
    open_parts.sort_unstable();
    open_parts.dedup();
    assert_eq!(
        cave.open_region_count(),
        open_parts.len(),
        "one region per island"
    );
}

#[test]
fn connecting_an_empty_grid_does_nothing() {
    let mut automaton = CellularAutomaton::new(SquareTopology::new(0, 0), Rule::MAZE);
    automaton.connect_open_regions();

    assert_eq!(automaton.open_region_count(), 0);
}
