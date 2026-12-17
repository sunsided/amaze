//! Tests of mazes with rooms.

use super::{RoomMaze, place_rooms};
use crate::generators::{CellStep, RecursiveBacktracker, Wilson};
use crate::topology::{HexTopology, PassageGrid, SquareTopology, Topology};

/// Returns the number of open passages from room cells to cells outside their room.
fn door_count<T: Topology>(grid: &PassageGrid<T>, rooms: &[Vec<usize>]) -> usize {
    rooms
        .iter()
        .map(|room| {
            room.iter()
                .flat_map(|&cell| grid.open_neighbours(cell))
                .filter(|next| !room.contains(next))
                .count()
        })
        .sum()
}

#[test]
fn rooms_are_open_and_everything_is_connected() {
    for seed in 0..20 {
        let topology = SquareTopology::new(25, 18);
        let rooms = place_rooms(&topology, 8, 2, 5, seed);
        let maze = RoomMaze::new(&rooms, RecursiveBacktracker::new(seed), seed).generate(topology);

        assert!(maze.is_connected(), "seed {seed}");
        for room in &rooms {
            for &cell in room {
                let inside = maze
                    .topology()
                    .neighbours(cell)
                    .filter(|n| room.contains(n))
                    .count();
                let open = maze
                    .open_neighbours(cell)
                    .filter(|n| room.contains(n))
                    .count();
                assert_eq!(open, inside, "room cell {cell} is not fully open");
            }
        }
    }
}

#[test]
fn without_extra_doors_the_map_is_a_tree_of_parts() {
    let topology = SquareTopology::new(20, 20);
    let rooms = place_rooms(&topology, 5, 3, 4, 7);
    let maze = RoomMaze::new(&rooms, Wilson::new(1), 1).generate(topology);
    let with_extra = RoomMaze::new(&rooms, Wilson::new(1), 1)
        .with_extra_doors(4)
        .generate(topology);

    // Contracting every room to one cell leaves a tree: one door per room in a connected
    // maze.
    assert_eq!(door_count(&maze, &rooms), rooms.len());
    assert_eq!(door_count(&with_extra, &rooms), rooms.len() + 4);
}

#[test]
fn placed_rooms_keep_a_gap() {
    let topology = SquareTopology::new(40, 40);
    let rooms = place_rooms(&topology, 30, 2, 6, 3);
    assert!(rooms.len() > 10);

    for (a, room) in rooms.iter().enumerate() {
        for &cell in room {
            for next in topology.neighbours(cell) {
                assert!(
                    rooms
                        .iter()
                        .enumerate()
                        .all(|(b, other)| a == b || !other.contains(&next))
                );
            }
        }
    }
}

#[test]
fn rooms_work_on_hex_grids_and_rooms_splitting_the_maze() {
    // A full-height room column splits the maze in two; doors must join both halves.
    let topology = HexTopology::new(9, 6);
    let column: Vec<usize> = (0..6).map(|row| row * 9 + 4).collect();
    let maze = RoomMaze::new(core::slice::from_ref(&column), Wilson::new(3), 2).generate(topology);

    assert!(maze.is_connected());
}

#[test]
fn steps_replay_the_map() {
    let topology = SquareTopology::new(15, 15);
    let rooms = place_rooms(&topology, 4, 2, 4, 5);
    let mut steps = Vec::new();
    let maze = RoomMaze::new(&rooms, Wilson::new(4), 4).generate_with(topology, &mut steps);

    let carves = steps
        .iter()
        .filter(|s| matches!(s, CellStep::Carve { .. }))
        .count();
    assert_eq!(carves, maze.passage_count());
    assert_eq!(steps.last(), Some(&CellStep::Complete));
}

#[test]
#[should_panic(expected = "rooms share cell")]
fn overlapping_rooms_are_rejected() {
    let rooms = [vec![0, 1], vec![1, 2]];
    let _ = RoomMaze::new(&rooms, Wilson::new(1), 1).generate(SquareTopology::new(3, 3));
}
