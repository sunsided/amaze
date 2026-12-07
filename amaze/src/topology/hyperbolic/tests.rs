//! Tests of hyperbolic tilings.

use super::HyperbolicTopology;
use crate::generators::{MazeGenerator, RecursiveBacktracker, Wilson};
use crate::topology::Topology;

#[test]
fn rings_grow_like_the_heptagonal_tiling() {
    let tiling = HyperbolicTopology::new(7, 3, 4);
    let per_ring: Vec<usize> = (0..=4)
        .map(|r| tiling.cells().filter(|&c| tiling.ring(c) == r).count())
        .collect();

    assert_eq!(per_ring, [1, 7, 21, 56, 147]);
}

#[test]
fn neighbours_point_back_and_share_sides() {
    for (p, q) in [(7, 3), (5, 4), (4, 5), (8, 3)] {
        let tiling = HyperbolicTopology::new(p, q, 3);
        super::super::tests::assert_symmetric_with_shared_sides(&tiling);
        for cell in tiling.cells().filter(|&c| tiling.ring(c) < 3) {
            assert_eq!(
                tiling.neighbours(cell).count(),
                p,
                "{{{p}, {q}}} cell {cell}"
            );
        }
    }
}

#[test]
fn polygons_stay_in_the_disk() {
    let tiling = HyperbolicTopology::new(5, 4, 5);
    for cell in tiling.cells() {
        assert!(
            tiling
                .cell_polygon(cell)
                .iter()
                .all(|p| p.x.hypot(p.y) < 10.0)
        );
    }
}

#[test]
fn spanning_tree_generators_work() {
    let tiling = HyperbolicTopology::new(7, 3, 3);
    let cells = tiling.cell_count();
    for maze in [
        Wilson::new(2).generate(tiling.clone()),
        RecursiveBacktracker::new(2).generate(tiling.clone()),
    ] {
        let passages: usize = (0..cells).map(|c| maze.open_neighbours(c).count()).sum();
        assert_eq!(passages, 2 * (cells - 1));
    }
}

#[test]
#[should_panic(expected = "is not hyperbolic")]
fn euclidean_tilings_are_refused() {
    let _ = HyperbolicTopology::new(6, 3, 1);
}
