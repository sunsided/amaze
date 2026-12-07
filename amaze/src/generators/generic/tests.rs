//! Property tests for the generic generators across topologies.

use super::*;
use crate::generators::{MixedCell, NewestCell, OldestCell, RandomCell};
use crate::topology::{
    CairoTopology, HexTopology, OctagonSquareTopology, PassageGrid, PolarTopology, Portals,
    Square8Topology, SquareTopology, Topology, TriangleTopology, WrappedSquareTopology,
};

/// Seeds every generator is checked with.
const SEEDS: [u64; 4] = [1, 2, 42, 0xDEAD_BEEF];

/// Asserts that `generator` builds perfect, deterministic mazes on square, hex and 8-connected
/// grids of several shapes (8-connected ones without crossing diagonals), including degenerate ones, and ends its step stream with `Complete`.
fn assert_generates_perfect_mazes<G: MazeGenerator>(make: impl Fn(u64) -> G) {
    for seed in SEEDS {
        for (width, height) in [(1, 1), (1, 7), (7, 1), (9, 6), (16, 16)] {
            let square = make(seed).generate_steps(SquareTopology::new(width, height));
            let hex = make(seed).generate_steps(HexTopology::new(width, height));
            let zeta = make(seed).generate(Square8Topology::new(width, height));

            assert!(square.0.is_perfect(), "square {width}x{height} seed {seed}");
            assert!(hex.0.is_perfect(), "hex {width}x{height} seed {seed}");
            assert!(zeta.is_perfect(), "zeta {width}x{height} seed {seed}");
            assert_no_crossings(&zeta);
            let upsilon = make(seed).generate(OctagonSquareTopology::new(width, height));
            assert!(upsilon.is_perfect(), "upsilon {width}x{height} seed {seed}");
            let again = make(seed).generate(OctagonSquareTopology::new(width, height));
            assert_eq!(
                upsilon, again,
                "upsilon {width}x{height} seed {seed} is deterministic"
            );
            // A single triangle column is disconnected beyond two rows.
            let delta_width = width.max(2);
            let delta = make(seed).generate(TriangleTopology::new(delta_width, height));
            assert!(
                delta.is_perfect(),
                "delta {delta_width}x{height} seed {seed}"
            );
            let theta = make(seed).generate(PolarTopology::new(height));
            assert!(theta.is_perfect(), "theta {height} rings seed {seed}");
            // A lattice one square wide or high falls apart into pairs.
            let (cairo_width, cairo_height) = (width.max(2), height.max(2));
            let cairo = make(seed).generate(CairoTopology::new(cairo_width, cairo_height));
            assert!(
                cairo.is_perfect(),
                "cairo {cairo_width}x{cairo_height} seed {seed}"
            );
            let torus = make(seed).generate(WrappedSquareTopology::torus(width, height));
            assert!(torus.is_perfect(), "torus {width}x{height} seed {seed}");
            let klein = make(seed).generate(WrappedSquareTopology::klein(width, height));
            assert!(klein.is_perfect(), "klein {width}x{height} seed {seed}");
            let last = width * height - 1;
            if last > 0 {
                let portals = Portals::new(SquareTopology::new(width, height), vec![(0, last)]);
                assert!(
                    make(seed).generate(portals).is_perfect(),
                    "portals seed {seed}"
                );
            }
            assert_eq!(square.1.last(), Some(&CellStep::Complete));
            assert_eq!(
                make(seed).generate(SquareTopology::new(width, height)),
                square.0
            );
        }
    }
}

/// Asserts that no two open passages of `grid` cross.
fn assert_no_crossings<T: Topology>(grid: &PassageGrid<T>) {
    for cell in grid.topology().cells() {
        for slot in 0..grid.topology().slot_count(cell) {
            let crossing = grid.topology().crossing(cell, slot);
            let crossed =
                crossing.is_some_and(|(other, other_slot)| grid.is_open(other, other_slot));
            assert!(
                !(grid.is_open(cell, slot) && crossed),
                "crossing at cell {cell} slot {slot}"
            );
        }
    }
}

/// Asserts that the carve steps rebuild exactly the generated maze, on square and
/// 8-connected grids.
fn assert_carves_match_grid<G: MazeGenerator>(generator: &G) {
    assert_carves_replay(generator, SquareTopology::new(10, 8));
    assert_carves_replay(generator, Square8Topology::new(10, 8));
}

/// Asserts that replaying the carve steps on `topology` rebuilds the generated maze.
fn assert_carves_replay<G: MazeGenerator, T: Topology + Copy + PartialEq + std::fmt::Debug>(
    generator: &G,
    topology: T,
) {
    let (grid, steps) = generator.generate_steps(topology);
    let mut replay = PassageGrid::new(topology);
    for step in steps {
        if let CellStep::Carve { from, to } = step {
            replay.open_passage(from, to);
        }
    }

    assert_eq!(replay, grid);
}

#[test]
fn recursive_backtracker_is_perfect() {
    assert_generates_perfect_mazes(RecursiveBacktracker::new);
    assert_carves_match_grid(&RecursiveBacktracker::new(3));
}

#[test]
fn growing_tree_is_perfect_for_every_selector() {
    assert_generates_perfect_mazes(|seed| GrowingTree::new(seed, NewestCell));
    assert_generates_perfect_mazes(|seed| GrowingTree::new(seed, OldestCell));
    assert_generates_perfect_mazes(|seed| GrowingTree::new(seed, RandomCell));
    assert_generates_perfect_mazes(|seed| GrowingTree::new(seed, MixedCell::default()));
    assert_carves_match_grid(&GrowingTree::new(3, RandomCell));
}

#[test]
fn kruskal_is_perfect() {
    assert_generates_perfect_mazes(Kruskal::new);
    assert_carves_match_grid(&Kruskal::new(3));
}

#[test]
fn prim_is_perfect() {
    assert_generates_perfect_mazes(Prim::new);
    assert_carves_match_grid(&Prim::new(3));
}

#[test]
fn wilson_is_perfect() {
    assert_generates_perfect_mazes(Wilson::new);
    assert_carves_match_grid(&Wilson::new(3));
}

#[test]
fn aldous_broder_is_perfect() {
    assert_generates_perfect_mazes(AldousBroder::new);
    assert_carves_match_grid(&AldousBroder::new(3));
}

#[test]
fn hunt_and_kill_is_perfect() {
    assert_generates_perfect_mazes(HuntAndKill::new);
    assert_carves_match_grid(&HuntAndKill::new(3));
}

#[test]
fn empty_topology_yields_only_complete() {
    let (grid, steps) = Wilson::new(1).generate_steps(SquareTopology::new(0, 0));

    assert!(grid.is_perfect());
    assert_eq!(steps, vec![CellStep::Complete]);
}
