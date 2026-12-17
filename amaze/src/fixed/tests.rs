//! Tests of the allocation-free mazes: every generator carves a spanning tree, and the
//! analyses agree with what a tree implies.

use super::*;

/// The width of the test mazes, the largest the handheld uses.
const WIDTH: u8 = 10;

/// The height of the test mazes.
const HEIGHT: u8 = 8;

/// The number of cells of the test mazes.
const CELLS: usize = WIDTH as usize * HEIGHT as usize;

/// The bytes a test maze needs, for its bits and for scratch.
const BYTES: usize = FixedMaze::bytes_needed(WIDTH, HEIGHT);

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

/// Returns the number of open passages in `maze`.
fn passage_count(maze: &FixedMaze) -> usize {
    (0..maze.cell_count())
        .map(|cell| usize::from(maze.degree(cell)))
        .sum::<usize>()
        / 2
}

/// Asserts that `maze` is a spanning tree: connected, with one passage fewer than cells.
fn assert_perfect(maze: &FixedMaze) {
    let mut dist = [0; CELLS];
    distances(maze, 0, &mut dist);
    assert!(
        dist.iter().all(|&d| d != UNREACHED),
        "{maze:?} is not connected"
    );
    assert_eq!(passage_count(maze), CELLS - 1);
}

/// Runs `generate` on a fresh test maze for several seeds and checks each result.
fn check_generator(generate: impl Fn(&mut FixedMaze, &mut dyn FnMut() -> u16, &mut [u8])) {
    for seed in [1, 0x2545, 0xbeef, 0xffff] {
        let mut bits = [0; BYTES];
        let mut scratch = [0; BYTES];
        let mut rng = xorshift(seed);
        let mut maze = FixedMaze::new(WIDTH, HEIGHT, &mut bits).expect("fits");
        generate(&mut maze, &mut rng, &mut scratch);
        assert_perfect(&maze);
    }
}

#[test]
fn every_generator_carves_a_spanning_tree() {
    check_generator(|m, mut r, s| recursive_backtracker(m, &mut r, s));
    check_generator(|m, mut r, _| hunt_and_kill(m, &mut r));
    check_generator(|m, mut r, _| binary_tree(m, &mut r));
    check_generator(|m, mut r, _| sidewinder(m, &mut r));
    check_generator(|m, mut r, _| aldous_broder(m, &mut r));
    check_generator(|m, mut r, s| wilson(m, &mut r, s));
}

#[test]
fn new_rejects_bad_sizes() {
    let mut bits = [0; 64];
    assert!(FixedMaze::new(0, 4, &mut bits).is_none());
    assert!(FixedMaze::new(16, 16, &mut bits).is_none());
    assert!(FixedMaze::new(WIDTH, HEIGHT, &mut bits[..BYTES - 1]).is_none());
    assert!(FixedMaze::new(15, 17, &mut bits).is_some());
}

#[test]
fn passages_open_and_close_between_adjacent_cells_only() {
    let mut bits = [0; BYTES];
    let mut maze = FixedMaze::new(WIDTH, HEIGHT, &mut bits).expect("fits");

    assert!(maze.open(5, 15));
    assert!(maze.is_open(15, 5));
    assert!(!maze.open(9, 10), "the row ends between 9 and 10");
    assert!(!maze.is_open(9, 10));
    assert_eq!(maze.degree(5), 1);
    assert!(maze.close(15, 5));
    assert_eq!(maze.degree(5), 0);
}

#[test]
fn a_single_cell_maze_is_trivially_perfect() {
    let mut bits = [0; 1];
    let mut scratch = [0; 1];
    let mut rng = xorshift(7);
    let mut maze = FixedMaze::new(1, 1, &mut bits).expect("fits");
    recursive_backtracker(&mut maze, &mut rng, &mut scratch);
    wilson(&mut maze, &mut rng, &mut scratch);
    aldous_broder(&mut maze, &mut rng);

    let mut dist = [0; 1];
    assert_eq!(diameter(&maze, &mut dist), (0, 0));
}

#[test]
fn the_diameter_ends_at_dead_ends_of_a_tree() {
    let mut bits = [0; BYTES];
    let mut scratch = [0; BYTES];
    let mut rng = xorshift(0x1234);
    let mut maze = FixedMaze::new(WIDTH, HEIGHT, &mut bits).expect("fits");
    recursive_backtracker(&mut maze, &mut rng, &mut scratch);

    let mut dist = [0; CELLS];
    let (start, exit) = diameter(&maze, &mut dist);
    assert_eq!(maze.degree(start), 1);
    assert_eq!(maze.degree(exit), 1);
    assert_eq!(dist[usize::from(exit)], *dist.iter().max().expect("cells"));
}

#[test]
fn every_passage_of_a_tree_is_a_bridge() {
    let mut bits = [0; BYTES];
    let mut rng = xorshift(0x4321);
    let mut maze = FixedMaze::new(WIDTH, HEIGHT, &mut bits).expect("fits");
    hunt_and_kill(&mut maze, &mut rng);

    let mut dist = [0; CELLS];
    let mut count = 0;
    bridges(&mut maze, &mut dist, |a, b, smaller| {
        assert!(a < b);
        assert!(usize::from(smaller) * 2 <= CELLS);
        count += 1;
    });
    assert_eq!(count, CELLS - 1);
    assert_perfect(&maze);
}

#[test]
fn shortcuts_add_loops_that_are_not_bridges() {
    let mut bits = [0; BYTES];
    let mut scratch = [0; BYTES];
    let mut rng = xorshift(0x5555);
    let mut maze = FixedMaze::new(WIDTH, HEIGHT, &mut bits).expect("fits");
    recursive_backtracker(&mut maze, &mut rng, &mut scratch);

    let mut dist = [0; CELLS];
    let opened = add_shortcuts(&mut maze, &mut rng, 3, 10, &mut dist);
    assert!(opened > 0);
    assert_eq!(passage_count(&maze), CELLS - 1 + usize::from(opened));

    let mut bridge_count = 0;
    bridges(&mut maze, &mut dist, |_, _, _| bridge_count += 1);
    assert!(
        bridge_count < CELLS - 1,
        "each loop takes its cycle's passages off"
    );
}

#[test]
fn shortcuts_join_only_connected_cells_beyond_the_detour() {
    // A U through 0–1–3–2 in a 2 × 2 maze: the wall 0–2 is a detour of 3.
    let mut bits = [0; 1];
    let mut maze = FixedMaze::new(2, 2, &mut bits).expect("fits");
    for (a, b) in [(0, 1), (1, 3), (3, 2)] {
        maze.open(a, b);
    }

    let mut dist = [0; 4];
    let mut rng = xorshift(3);
    assert_eq!(add_shortcuts(&mut maze, &mut rng, 1, 3, &mut dist), 0);
    assert_eq!(add_shortcuts(&mut maze, &mut rng, 1, 2, &mut dist), 1);
    assert!(maze.is_open(0, 2));
}

#[test]
fn shortcuts_never_join_separate_parts() {
    // Two corridors, 0–1 and 2–3, with the wall 1–2 between them.
    let mut bits = [0; 1];
    let mut maze = FixedMaze::new(4, 1, &mut bits).expect("fits");
    maze.open(0, 1);
    maze.open(2, 3);

    let mut dist = [0; 4];
    let mut rng = xorshift(5);
    assert_eq!(add_shortcuts(&mut maze, &mut rng, 1, 0, &mut dist), 0);
    assert!(!maze.is_open(1, 2));
}
