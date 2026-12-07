//! Tests of chiseled paths.

use super::ChiseledPath;
use crate::topology::{HexTopology, Masked, SquareTopology, Topology};

/// Asserts that the open cells form one simple path from `start` to `goal` that never
/// touches itself.
fn assert_simple_path(topology: &impl Topology, open: &[bool], start: usize, goal: usize) {
    for cell in topology.cells().filter(|&c| open[c]) {
        let degree = topology.neighbours(cell).filter(|&n| open[n]).count();
        let expected = if cell == start || cell == goal { 1 } else { 2 };
        assert_eq!(degree, expected, "cell {cell}");
    }
}

#[test]
fn square_paths_are_simple_and_untouching() {
    let grid = SquareTopology::new(24, 16);
    for seed in 0..6 {
        let open = ChiseledPath::new(&grid, 0, 24 * 16 - 1, seed)
            .carve()
            .unwrap();
        assert_simple_path(&grid, &open, 0, 24 * 16 - 1);
    }
}

#[test]
fn hex_paths_are_simple_and_untouching() {
    let hex = HexTopology::new(15, 11);
    let goal = hex.cell_count() - 1;
    let open = ChiseledPath::new(&hex, 3, goal, 2).carve().unwrap();

    assert_simple_path(&hex, &open, 3, goal);
}

#[test]
fn heavy_cells_are_avoided() {
    // Make the top half heavy: paths between the left and right middle should dip south.
    let (width, height) = (20, 14);
    let grid = SquareTopology::new(width, height);
    let weights: Vec<f64> = (0..width * height)
        .map(|c| if c / width < height / 2 { 50.0 } else { 1.0 })
        .collect();
    let (start, goal) = ((height / 2) * width, (height / 2) * width + width - 1);
    let mut north = 0;
    for seed in 0..5 {
        let open = ChiseledPath::new(&grid, start, goal, seed)
            .with_weights(weights.clone())
            .carve()
            .unwrap();
        north += (0..width * height / 2).filter(|&c| open[c]).count();
    }

    assert_eq!(north, 0);
}

#[test]
fn every_closed_cell_is_reported_once() {
    let grid = SquareTopology::new(10, 8);
    let mut closed = Vec::new();
    let open = ChiseledPath::new(&grid, 0, 79, 1)
        .carve_with(|cell| closed.push(cell))
        .unwrap();

    closed.sort_unstable();
    closed.dedup();
    assert_eq!(closed.len() + open.iter().filter(|&&o| o).count(), 80);
}

#[test]
fn unreachable_or_missing_goals_give_nothing() {
    let grid = SquareTopology::new(5, 5);
    // Without the middle column, kept cell 3 is the top-right corner, cut off from cell 0.
    let wall = Masked::new(grid, |c| c % 5 != 2);

    assert_eq!(ChiseledPath::new(&grid, 0, 25, 1).carve(), None);
    assert_eq!(ChiseledPath::new(&wall, 0, 3, 1).carve(), None);
}

#[test]
fn same_seed_gives_same_path() {
    let grid = SquareTopology::new(16, 16);

    assert_eq!(
        ChiseledPath::new(&grid, 0, 255, 7).carve(),
        ChiseledPath::new(&grid, 0, 255, 7).carve()
    );
    assert_ne!(
        ChiseledPath::new(&grid, 0, 255, 7).carve(),
        ChiseledPath::new(&grid, 0, 255, 8).carve()
    );
}
