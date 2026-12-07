//! Tests of the unicursal labyrinths.

use super::{classical, unicursal};
use crate::generators::{MazeGenerator, RecursiveBacktracker, Wilson};
use crate::topology::{PassageGrid, SquareTopology, Topology};

/// Asserts that `grid` is one closed loop through every cell.
fn assert_single_loop(grid: &PassageGrid<SquareTopology>) {
    let cells = grid.topology().cell_count();
    assert!(grid.topology().cells().all(|cell| grid.degree(cell) == 2));
    assert!(grid.is_connected());
    assert_eq!(
        grid.passage_count(),
        cells,
        "a loop has as many passages as cells"
    );
}

#[test]
fn unicursal_turns_perfect_mazes_into_one_loop() {
    for (width, height) in [(1, 1), (1, 5), (6, 4), (9, 9)] {
        for seed in [1, 2, 42] {
            let maze = Wilson::new(seed).generate(SquareTopology::new(width, height));
            assert_single_loop(&unicursal(&maze));
            let maze = RecursiveBacktracker::new(seed).generate(SquareTopology::new(width, height));
            assert_single_loop(&unicursal(&maze));
        }
    }
}

#[test]
fn opening_the_loop_gives_a_path_with_two_ends() {
    let maze = Wilson::new(7).generate(SquareTopology::new(5, 5));
    let mut labyrinth = unicursal(&maze);
    labyrinth.close_passage(0, 1);

    let ends = labyrinth
        .topology()
        .cells()
        .filter(|&cell| labyrinth.degree(cell) == 1);
    assert_eq!(ends.collect::<Vec<_>>(), [0, 1]);
    assert!(labyrinth.is_perfect());
}

#[test]
#[should_panic(expected = "perfect maze")]
fn unicursal_rejects_imperfect_mazes() {
    let _ = unicursal(&PassageGrid::new(SquareTopology::new(2, 2)));
}

#[test]
fn classical_labyrinth_is_one_path_through_every_cell() {
    for cells_per_ring in [4, 8, 24, 32] {
        let labyrinth = classical(cells_per_ring);
        let topology = labyrinth.topology();
        assert!(labyrinth.is_perfect());

        let entrance = topology.cell_at(7, cells_per_ring - 1);
        let ends: Vec<_> = topology
            .cells()
            .filter(|&c| labyrinth.degree(c) == 1)
            .collect();
        assert_eq!(
            ends,
            [0, entrance],
            "the path runs from the entrance to the centre"
        );
        assert!(topology.cells().all(|c| labyrinth.degree(c) <= 2));
    }
}

/// Returns the cells of the single path in `grid` from `start`, in order.
fn walk<T: Topology>(grid: &PassageGrid<T>, start: usize) -> Vec<usize> {
    let mut path = vec![start];
    let mut previous = None;
    while let Some(next) = grid
        .open_neighbours(path[path.len() - 1])
        .find(|&n| Some(n) != previous)
    {
        previous = Some(path[path.len() - 1]);
        path.push(next);
    }

    path
}

#[test]
fn classical_labyrinth_laps_the_circuits_in_the_cretan_order() {
    let labyrinth = classical(8);
    let topology = labyrinth.topology();
    let path = walk(&labyrinth, topology.cell_at(7, 7));
    assert_eq!(path.len(), topology.cell_count());

    // Runs of more than two cells in one ring are laps; shorter ones cross the ring.
    let rings: Vec<usize> = path.iter().map(|&cell| topology.position(cell).0).collect();
    let laps: Vec<usize> = rings
        .chunk_by(|a, b| a == b)
        .filter(|run| run.len() > 2)
        .map(|run| 8 - run[0])
        .collect();
    assert_eq!(laps, [3, 2, 1, 4, 7, 6, 5]);
    assert_eq!(path.last(), Some(&0), "the path ends in the centre");
}
