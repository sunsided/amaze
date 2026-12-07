//! Tests of the heuristic-search adapter.

use super::{RealTimeAgent, shortest_path, shortest_path_bidirectional};
use crate::generators::{MazeGenerator, RecursiveBacktracker, Wilson};
use crate::postprocess::braid;
use crate::topology::{HexTopology, PassageGrid, SquareTopology, Topology};

/// Returns the number of steps on a shortest path between `a` and `b`, by breadth-first
/// distances; `None` when `b` is unreachable or not a cell.
fn steps<T: Topology>(grid: &PassageGrid<T>, a: usize, b: usize) -> Option<usize> {
    grid.distances(a).get(b).copied().flatten()
}

#[test]
fn a_star_and_bidirectional_find_shortest_paths_in_braided_mazes() {
    let mut maze = RecursiveBacktracker::new(4).generate(SquareTopology::new(20, 14));
    braid(&mut maze, 0.6, 4);
    let goal = maze.topology().cell_count() - 1;

    let forward = shortest_path(&maze, 0, goal).expect("connected");
    let both = shortest_path_bidirectional(&maze, 0, goal).expect("connected");

    assert_eq!(forward.len() - 1, steps(&maze, 0, goal).expect("connected"));
    assert_eq!(both.len(), forward.len());
    for path in [&forward, &both] {
        assert!(
            path.windows(2)
                .all(|pair| maze.open_neighbours(pair[0]).any(|n| n == pair[1]))
        );
    }
}

#[test]
fn the_real_time_agent_converges_on_a_hex_maze() {
    let maze = Wilson::new(9).generate(HexTopology::new(9, 7));
    let goal = maze.topology().cell_count() - 1;
    let shortest = shortest_path(&maze, 0, goal).expect("connected");
    let mut agent = RealTimeAgent::new(&maze, 0, goal);

    let first = agent.trial().expect("reachable");
    let mut last = first.clone();
    for _ in 0..200 {
        last = agent.trial().expect("reachable");
        if last == shortest {
            break;
        }
    }

    assert!(first.len() >= shortest.len());
    assert_eq!(last, shortest);
    assert!(agent.learned(0).is_some());
}

#[test]
fn unreachable_and_foreign_cells_give_none() {
    let closed = PassageGrid::new(SquareTopology::new(3, 3));

    assert_eq!(shortest_path(&closed, 0, 8), None);
    assert_eq!(shortest_path_bidirectional(&closed, 0, 8), None);
    assert_eq!(shortest_path(&closed, 0, 9), None);
    assert_eq!(RealTimeAgent::new(&closed, 0, 8).trial(), None);
    assert_eq!(shortest_path(&closed, 4, 4), Some(vec![4]));
}
