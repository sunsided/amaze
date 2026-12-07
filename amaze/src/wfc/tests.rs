//! Tests of Wave Function Collapse.

use super::samples::roads;
use super::{Tile, Tileset, TilesetError, Wfc, WfcError, WfcStep};
use crate::topology::{HexTopology, SquareTopology, Topology, Wrap, WrappedSquareTopology};

/// Asserts that every pair of neighbours in `tiles` touches with equal sockets.
fn assert_fits(topology: &impl Topology, tileset: &Tileset, tiles: &[usize]) {
    for cell in topology.cells() {
        for (slot, neighbour) in topology.neighbour_slots(cell) {
            let back = topology.opposite_slot(cell, slot).unwrap();
            let (a, b) = (
                &tileset.tiles()[tiles[cell]],
                &tileset.tiles()[tiles[neighbour]],
            );
            assert_eq!(
                a.sockets[slot], b.sockets[back],
                "cells {cell} and {neighbour}"
            );
        }
    }
}

#[test]
fn square_road_tilings_fit_everywhere() {
    let grid = SquareTopology::new(16, 12);
    let tileset = roads();
    for seed in 0..10 {
        let tiles = Wfc::new(&grid, &tileset, seed).solve().unwrap();

        assert_fits(&grid, &tileset, &tiles);
        assert!(tiles.iter().any(|&t| t != 0), "seed {seed}: no road at all");
    }
}

#[test]
fn large_road_tilings_fit_after_the_heap_is_rebuilt() {
    // Over 10,000 cells push many more heap entries than cells, so the entropy heap is
    // rebuilt several times on the way.
    let grid = SquareTopology::new(120, 90);
    let tileset = roads();
    let tiles = Wfc::new(&grid, &tileset, 3).solve().unwrap();

    assert_fits(&grid, &tileset, &tiles);
}

#[test]
fn hex_tilings_fit_too() {
    let grid = HexTopology::new(10, 8);
    let tileset = Tileset::new(vec![
        Tile::new(2.0, vec![0; 6]),
        Tile::new(2.0, vec![1; 6]),
        Tile::new(1.0, vec![0, 0, 0, 1, 1, 1]),
        Tile::new(1.0, vec![1, 1, 1, 0, 0, 0]),
    ])
    .unwrap();

    for seed in 0..5 {
        let tiles = Wfc::new(&grid, &tileset, seed).solve().unwrap();
        assert_fits(&grid, &tileset, &tiles);
    }
}

#[test]
fn alternating_stripes_fit() {
    // Tiles 0 and 1 must alternate east-west; tiles 2 and 3 only chain with themselves.
    let tileset = Tileset::new(vec![
        Tile::new(1.0, vec![0, 1, 0, 2]),
        Tile::new(1.0, vec![0, 2, 0, 1]),
        Tile::new(5.0, vec![0, 3, 0, 3]),
        Tile::new(5.0, vec![9, 1, 9, 2]),
    ])
    .unwrap();
    let grid = SquareTopology::new(9, 5);

    for seed in 0..5 {
        let tiles = Wfc::new(&grid, &tileset, seed).solve().unwrap();
        assert_fits(&grid, &tileset, &tiles);
    }
}

/// Returns two tiles that must alternate east-west: a 2-colouring of the rows.
fn alternating() -> Tileset {
    Tileset::new(vec![
        Tile::new(1.0, vec![0, 1, 0, 2]),
        Tile::new(1.0, vec![0, 2, 0, 1]),
    ])
    .unwrap()
}

#[test]
fn backtracking_proves_an_odd_ring_impossible() {
    // An odd ring cannot alternate, yet every cell starts arc consistent: only choices
    // and backtracking find out.
    let ring = WrappedSquareTopology::new(5, 1, Wrap::Periodic, Wrap::Bounded);
    let mut backtracks = 0;
    let result = Wfc::new(&ring, &alternating(), 1)
        .solve_with(|step| backtracks += usize::from(matches!(step, WfcStep::Backtrack { .. })));

    assert_eq!(result, Err(WfcError::Unsatisfiable));
    assert!(backtracks > 0);
    assert_eq!(
        Wfc::new(&ring, &alternating(), 1).with_budget(0).solve(),
        Err(WfcError::BudgetExhausted)
    );

    let even = WrappedSquareTopology::new(6, 1, Wrap::Periodic, Wrap::Bounded);
    let tiles = Wfc::new(&even, &alternating(), 1).solve().unwrap();
    assert_fits(&even, &alternating(), &tiles);
}

#[test]
fn impossible_rules_are_reported() {
    // North must match south, but the only tile has different sockets there.
    let tileset = Tileset::new(vec![Tile::new(1.0, vec![0, 5, 1, 5])]).unwrap();
    let grid = SquareTopology::new(3, 3);

    assert_eq!(
        Wfc::new(&grid, &tileset, 1).solve(),
        Err(WfcError::Unsatisfiable)
    );
    assert_eq!(
        Wfc::new(&grid, &tileset, 1).with_budget(0).solve(),
        Err(WfcError::Unsatisfiable)
    );
}

#[test]
fn bad_tilesets_are_rejected() {
    assert_eq!(Tileset::new(vec![]), Err(TilesetError::Empty));
    assert_eq!(
        Tileset::new(vec![Tile::new(0.0, vec![0; 4])]),
        Err(TilesetError::BadWeight(0))
    );
    assert_eq!(
        Tileset::new(vec![Tile::new(1.0, vec![0; 4]); 65]),
        Err(TilesetError::TooManyTiles)
    );
}

#[test]
fn steps_report_every_cell() {
    let grid = SquareTopology::new(8, 6);
    let mut decided = vec![false; grid.cell_count()];
    let tiles = Wfc::new(&grid, &roads(), 2)
        .solve_with(|step| match step {
            WfcStep::Collapse { cell, .. } | WfcStep::Settle { cell, .. } => decided[cell] = true,
            WfcStep::Backtrack { .. } => {}
        })
        .unwrap();

    assert_eq!(tiles.len(), 48);
    assert!(decided.iter().all(|&d| d));
}

#[test]
fn same_seed_gives_same_tiling() {
    let grid = SquareTopology::new(12, 9);
    let tileset = roads();

    assert_eq!(
        Wfc::new(&grid, &tileset, 5).solve(),
        Wfc::new(&grid, &tileset, 5).solve()
    );
    assert_ne!(
        Wfc::new(&grid, &tileset, 5).solve(),
        Wfc::new(&grid, &tileset, 6).solve()
    );
}
