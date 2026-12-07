//! Tests of passage-grid distances.

use super::PassageGrid;
use crate::generators::{MazeGenerator, RecursiveBacktracker, Wilson};
use crate::topology::{HexTopology, SquareTopology, Topology};

/// Returns the largest distance between any two cells, by a sweep from every cell.
fn brute_diameter<T: Topology>(grid: &PassageGrid<T>) -> usize {
    (0..grid.topology().cell_count())
        .filter_map(|c| grid.distances(c).into_iter().flatten().max())
        .max()
        .unwrap_or(0)
}

#[test]
fn diameters_of_perfect_mazes_are_exact() {
    for seed in 0..6 {
        let square = RecursiveBacktracker::new(seed).generate(SquareTopology::new(9, 7));
        let hex = Wilson::new(seed).generate(HexTopology::new(7, 6));

        for (start, length, brute) in [
            (
                square.diameter(0),
                square.diameter(0).2,
                brute_diameter(&square),
            ),
            (hex.diameter(5), hex.diameter(5).2, brute_diameter(&hex)),
        ] {
            assert_eq!(length, brute, "seed {seed}");
            assert!(start.0 < start.1);
        }

        let (a, b, length) = square.diameter(0);
        assert_eq!(square.distances(a)[b], Some(length));
    }
}

#[test]
fn several_sources_give_the_nearest_distance() {
    let grid = RecursiveBacktracker::new(3).generate(SquareTopology::new(8, 8));
    let sources = [0, 27, 63];
    let combined = grid.distances_from(sources);
    let singles: Vec<Vec<Option<usize>>> = sources.iter().map(|&s| grid.distances(s)).collect();

    for cell in 0..64 {
        let nearest = singles.iter().filter_map(|d| d[cell]).min();
        assert_eq!(combined[cell], nearest, "cell {cell}");
    }
}

#[test]
fn unreachable_cells_have_no_distance() {
    let mut grid = PassageGrid::new(SquareTopology::new(4, 1));
    grid.open_passage(0, 1);

    assert_eq!(grid.distances_from([0]), [Some(0), Some(1), None, None]);
    assert_eq!(grid.diameter(3), (3, 3, 0));
    assert_eq!(grid.distances_from([]), [None; 4]);
}
