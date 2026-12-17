//! Property tests of `amaze::fixed`: every generator carves a spanning tree on any grid
//! of up to 255 cells, and the analyses agree with a plain breadth-first search.

use amaze::fixed::{
    FixedMaze, UNREACHED, add_shortcuts, aldous_broder, binary_tree, bridges, diameter, distances,
    hunt_and_kill, recursive_backtracker, sidewinder, wilson,
};
use proptest::prelude::*;
use std::collections::VecDeque;

/// The number of `fixed` generators [`carve`] chooses from.
const GENERATORS: u8 = 6;

/// Returns a 16-bit xorshift generator started at `seed`, which must not be zero.
fn xorshift(seed: u16) -> impl FnMut() -> u16 {
    let mut state = seed;
    move || {
        state ^= state << 7;
        state ^= state >> 9;
        state ^= state << 8;
        state
    }
}

/// Carves `maze` with generator number `which` (below [`GENERATORS`]).
fn carve(maze: &mut FixedMaze, which: u8, seed: u16) {
    let mut rng = xorshift(seed);
    let mut scratch = [0; 64];
    match which {
        0 => recursive_backtracker(maze, &mut rng, &mut scratch),
        1 => hunt_and_kill(maze, &mut rng),
        2 => binary_tree(maze, &mut rng),
        3 => sidewinder(maze, &mut rng),
        4 => aldous_broder(maze, &mut rng),
        _ => wilson(maze, &mut rng, &mut scratch),
    }
}

/// Returns the passage distances from `from` by a queue-based breadth-first search.
fn reference_distances(maze: &FixedMaze, from: u8) -> Vec<u8> {
    let mut dist = vec![UNREACHED; usize::from(maze.cell_count())];
    let mut queue = VecDeque::from([from]);
    dist[usize::from(from)] = 0;
    while let Some(cell) = queue.pop_front() {
        for next in maze.neighbours(cell) {
            if dist[usize::from(next)] == UNREACHED {
                dist[usize::from(next)] = dist[usize::from(cell)] + 1;
                queue.push_back(next);
            }
        }
    }

    dist
}

/// Returns the number of open passages in `maze`.
fn passage_count(maze: &FixedMaze) -> usize {
    (0..maze.cell_count())
        .map(|cell| usize::from(maze.degree(cell)))
        .sum::<usize>()
        / 2
}

/// Grid sizes with at least one and at most 255 cells.
fn size() -> impl Strategy<Value = (u8, u8)> {
    (1..=255_u8, 1..=255_u8).prop_filter("at most 255 cells", |&(w, h)| {
        u16::from(w) * u16::from(h) <= 255
    })
}

proptest! {
    #[test]
    fn every_generator_carves_a_spanning_tree(
        (width, height) in size(),
        which in 0..GENERATORS,
        seed in 1..=u16::MAX,
    ) {
        let mut bits = [0; 64];
        let mut maze = FixedMaze::new(width, height, &mut bits).expect("the size fits");
        carve(&mut maze, which, seed);

        let dist = reference_distances(&maze, 0);
        prop_assert!(dist.iter().all(|&d| d != UNREACHED), "the maze is connected");
        prop_assert_eq!(passage_count(&maze), usize::from(maze.cell_count()) - 1);
    }

    #[test]
    fn distances_match_a_breadth_first_search(
        (width, height) in size(),
        seed in 1..=u16::MAX,
        loops in 0..8_u8,
    ) {
        let mut bits = [0; 64];
        let mut maze = FixedMaze::new(width, height, &mut bits).expect("the size fits");
        carve(&mut maze, 0, seed);
        let mut dist = [0; 255];
        add_shortcuts(&mut maze, &mut xorshift(seed), loops, 2, &mut dist);

        let from = u8::try_from(seed % u16::from(maze.cell_count())).expect("below the cell count");
        let farthest = distances(&maze, from, &mut dist);
        let reference = reference_distances(&maze, from);
        prop_assert_eq!(&dist[..reference.len()], reference.as_slice());
        prop_assert_eq!(dist[usize::from(farthest)], *reference.iter().max().expect("a cell"));

        let (start, end) = diameter(&maze, &mut dist);
        prop_assert_eq!(dist[usize::from(start)], 0);
        prop_assert_eq!(dist[usize::from(end)], *reference_distances(&maze, start).iter().max().expect("a cell"));
    }

    #[test]
    fn bridges_are_exactly_the_passages_that_disconnect(
        (width, height) in (1..=12_u8, 1..=12_u8),
        seed in 1..=u16::MAX,
        loops in 0..6_u8,
    ) {
        let mut bits = [0; 64];
        let mut maze = FixedMaze::new(width, height, &mut bits).expect("the size fits");
        carve(&mut maze, 1, seed);
        let mut dist = [0; 255];
        add_shortcuts(&mut maze, &mut xorshift(seed), loops, 2, &mut dist);

        let mut reported = Vec::new();
        bridges(&mut maze, &mut dist, |a, b, smaller| reported.push((a, b, smaller)));

        let mut expected = Vec::new();
        for a in 0..maze.cell_count() {
            for b in maze.neighbours(a).filter(|&b| b > a).collect::<Vec<_>>() {
                maze.close(a, b);
                let from_a = reference_distances(&maze, a);
                if from_a[usize::from(b)] == UNREACHED {
                    let side_a = from_a.iter().filter(|&&d| d != UNREACHED).count();
                    let side_b = reference_distances(&maze, b).iter().filter(|&&d| d != UNREACHED).count();
                    expected.push((a, b, u8::try_from(side_a.min(side_b)).expect("at most 255 cells")));
                }
                maze.open(a, b);
            }
        }
        prop_assert_eq!(reported, expected);
    }
}
