//! Tests of the texture measures.

use super::Texture;
use crate::generators::{MazeGenerator, RecursiveBacktracker, Wilson};
use crate::topology::{HexTopology, Layered, PassageGrid, SquareTopology, Topology};

/// Returns a 5 × 1 corridor.
fn corridor() -> PassageGrid<SquareTopology> {
    let mut grid = PassageGrid::new(SquareTopology::new(5, 1));
    (0..4).for_each(|cell| grid.open_passage(cell, cell + 1));

    grid
}

#[test]
fn a_straight_corridor_is_all_river_and_no_turns() {
    let texture = Texture::measure(&corridor());

    assert_eq!(texture.dead_end_ratio, 0.4);
    assert_eq!(texture.branching, 0.0);
    assert_eq!(texture.river, 3.0);
    assert_eq!(texture.bias, 1.0);
    assert_eq!(texture.solution_ratio, 1.0);
    assert_eq!(texture.turns_per_step, 0.0);
}

#[test]
fn a_staircase_turns_every_step() {
    let mut grid = PassageGrid::new(SquareTopology::new(3, 3));
    for (a, b) in [(0, 1), (1, 4), (4, 5), (5, 8)] {
        grid.open_passage(a, b);
    }
    let texture = Texture::measure_between(&grid, 0, 8);

    assert_eq!(texture.turns_per_step, 0.75);
    assert_eq!(texture.bias, 0.0);
    assert!((texture.solution_ratio - 5.0 / 9.0).abs() < 1e-12);
}

#[test]
fn generators_differ_as_pullen_describes() {
    let size = || SquareTopology::new(32, 32);
    let backtracker = Texture::measure(&RecursiveBacktracker::new(3).generate(size()));
    let wilson = Texture::measure(&Wilson::new(3).generate(size()));

    // The backtracker winds with few dead ends; Wilson's uniform trees branch more.
    assert!(backtracker.dead_end_ratio < 0.15, "{backtracker:?}");
    assert!(wilson.dead_end_ratio > 0.25, "{wilson:?}");
    assert!(backtracker.river > 2.0 * wilson.river);
    assert!(backtracker.solution_ratio > wilson.solution_ratio);
}

#[test]
fn ratios_stay_in_range_on_hex_mazes() {
    let texture = Texture::measure(&Wilson::new(2).generate(HexTopology::new(12, 10)));

    for value in [
        texture.dead_end_ratio,
        texture.branching,
        texture.solution_ratio,
        texture.turns_per_step,
    ] {
        assert!((0.0..=1.0).contains(&value), "{texture:?}");
    }
    assert!((-1.0..=1.0).contains(&texture.bias));
}

#[test]
fn disconnected_endpoints_and_empty_grids_measure_zero() {
    let grid = PassageGrid::new(SquareTopology::new(3, 1));
    let texture = Texture::measure_between(&grid, 0, 2);

    assert_eq!(texture.solution_ratio, 0.0);
    assert_eq!(texture.dead_end_ratio, 0.0);
    assert_eq!(
        Texture::measure(&PassageGrid::new(SquareTopology::new(0, 0))),
        Texture::default()
    );
}

#[test]
fn a_turn_across_stairs_still_counts() {
    let topology = Layered::new(SquareTopology::new(2, 2), 2);
    let mut grid = PassageGrid::new(topology);
    // East on the bottom level, up the stairs, then south on the top level.
    for (a, b) in [(0, 1), (1, 5), (5, 7)] {
        grid.open_passage(a, b);
    }

    let texture = Texture::measure_between(&grid, 0, 7);

    assert_eq!(grid.topology().cell_count(), 8);
    assert!((texture.turns_per_step - 1.0 / 3.0).abs() < 1e-9);
}
