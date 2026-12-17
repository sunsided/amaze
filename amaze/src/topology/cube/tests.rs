//! Tests of the cube surface.

use super::CubeTopology;
use crate::collections::HashSet;
use crate::generators::{Kruskal, MazeGenerator, RecursiveBacktracker};
use crate::topology::Topology;

#[test]
fn every_cell_has_four_distinct_neighbours_that_point_back() {
    for size in 1..=5 {
        let cube = CubeTopology::new(size);
        for cell in cube.cells() {
            let neighbours: HashSet<usize> = cube.neighbours(cell).collect();
            assert_eq!(neighbours.len(), 4, "size {size}, cell {cell}");
            for slot in 0..4 {
                let other = cube.neighbour(cell, slot).unwrap();
                let back = cube.opposite_slot(cell, slot).unwrap();
                assert_eq!(
                    cube.neighbour(other, back),
                    Some(cell),
                    "size {size}, cell {cell}"
                );
            }
        }
    }
}

#[test]
fn folds_join_the_expected_faces() {
    let cube = CubeTopology::new(3);
    let faces =
        |cell: usize| -> HashSet<usize> { cube.neighbours(cell).map(|n| cube.face(n)).collect() };
    // A corner cell of the front face touches its own face and two others.
    let front_corner = 2 * 9;

    assert_eq!(faces(front_corner), HashSet::from([2, 0, 1]));
    // The middle of a face only touches its own face.
    assert_eq!(faces(4 * 9 + 4), HashSet::from([4]));
    // Every face borders the four faces that are not itself or its opposite.
    let opposite = [5, 3, 4, 1, 2, 0];
    for (face, opposite) in opposite.into_iter().enumerate() {
        let touched: HashSet<usize> = (face * 9..face * 9 + 9)
            .flat_map(|c| cube.neighbours(c).map(|n| cube.face(n)).collect::<Vec<_>>())
            .filter(|&f| f != face)
            .collect();
        assert_eq!(touched.len(), 4, "face {face}");
        assert!(!touched.contains(&opposite), "face {face}");
    }
}

#[test]
fn generators_make_perfect_mazes_on_it() {
    let cube = CubeTopology::new(6);
    for maze in [
        RecursiveBacktracker::new(3).generate(cube.clone()),
        Kruskal::new(3).generate(cube.clone()),
    ] {
        let reached = maze.distances(0).iter().filter(|d| d.is_some()).count();

        assert_eq!(maze.passage_count(), cube.cell_count() - 1);
        assert_eq!(reached, cube.cell_count());
    }
}

#[test]
fn faces_next_to_each_other_in_the_net_share_their_drawn_edge() {
    let cube = CubeTopology::new(4);
    let net_neighbours = [(0, 2), (1, 2), (2, 3), (3, 4), (2, 5)];
    for cell in cube.cells() {
        for other in cube.neighbours(cell) {
            let pair = (
                cube.face(cell).min(cube.face(other)),
                cube.face(cell).max(cube.face(other)),
            );
            if pair.0 == pair.1 || net_neighbours.contains(&pair) {
                let a = cube.cell_polygon(cell);
                let b = cube.cell_polygon(other);
                let shared = a.iter().filter(|p| b.contains(p)).count();
                assert_eq!(shared, 2, "cells {cell} and {other}");
            }
        }
    }
}
