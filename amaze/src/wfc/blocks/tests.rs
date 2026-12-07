//! Tests of block-wise model synthesis.

use super::BlockSynthesis;
use crate::wfc::{Tile, Tileset, WfcError};

/// Returns the 16 road pieces of a square grid: socket 1 where a road leaves the tile.
fn roads() -> Tileset {
    let tiles = (0..16_u32).map(|mask| {
        Tile::new(
            if mask == 0 { 4.0 } else { 1.0 },
            (0..4).map(|bit| (mask >> bit) & 1).collect(),
        )
    });

    Tileset::new(tiles.collect()).unwrap()
}

/// Asserts that every pair of neighbours in a `width`-wide map touches with equal sockets.
fn assert_fits(tileset: &Tileset, map: &[usize], width: usize) {
    let socket = |cell: usize, slot: usize| tileset.tiles()[map[cell]].sockets[slot];
    for cell in 0..map.len() {
        if cell % width + 1 < width {
            assert_eq!(socket(cell, 1), socket(cell + 1, 3), "east of {cell}");
        }

        if cell + width < map.len() {
            assert_eq!(socket(cell, 2), socket(cell + width, 0), "south of {cell}");
        }
    }
}

#[test]
fn large_maps_fit_on_every_edge() {
    let tileset = roads();
    for seed in 0..3 {
        let map = BlockSynthesis::new(&tileset, seed).solve(96, 64).unwrap();
        assert_fits(&tileset, &map, 96);
    }
}

#[test]
fn tight_rules_need_punched_retries_but_fit() {
    // Pipes that must continue straight: corners only, so many local choices dead-end.
    let tileset = Tileset::new(vec![
        Tile::new(1.0, vec![1, 1, 0, 0]),
        Tile::new(1.0, vec![0, 1, 1, 0]),
        Tile::new(1.0, vec![0, 0, 1, 1]),
        Tile::new(1.0, vec![1, 0, 0, 1]),
        Tile::new(1.0, vec![0, 0, 0, 0]),
    ])
    .unwrap();

    let map = BlockSynthesis::new(&tileset, 2)
        .with_block(8)
        .solve(60, 40)
        .unwrap();
    assert_fits(&tileset, &map, 60);
}

#[test]
fn every_block_is_streamed_and_covers_the_map() {
    let tileset = roads();
    let mut covered = vec![false; 50 * 30];
    BlockSynthesis::new(&tileset, 1)
        .with_block(10)
        .solve_with(50, 30, |block, map| {
            for y in block.y..block.y + block.height {
                for x in block.x..block.x + block.width {
                    covered[y * 50 + x] = true;
                    assert!(map[y * 50 + x].is_some());
                }
            }
        })
        .unwrap();

    assert!(covered.iter().all(|&c| c));
}

#[test]
fn impossible_tilesets_fail() {
    let tileset = Tileset::new(vec![Tile::new(1.0, vec![0, 5, 1, 5])]).unwrap();

    assert_eq!(
        BlockSynthesis::new(&tileset, 1).solve(20, 20),
        Err(WfcError::BudgetExhausted)
    );
}

#[test]
fn same_seed_gives_same_map() {
    let tileset = roads();

    assert_eq!(
        BlockSynthesis::new(&tileset, 4).solve(64, 48),
        BlockSynthesis::new(&tileset, 4).solve(64, 48)
    );
}
