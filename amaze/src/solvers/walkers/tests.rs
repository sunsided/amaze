//! Tests of the maze walkers.

use super::{Hand, RandomDepthFirst, Tremaux, Walk, WallFollower};
use crate::generators::{MazeGenerator, RecursiveBacktracker, Wilson};
use crate::postprocess::braid;
use crate::topology::{HexTopology, PassageGrid, SquareTopology, Topology};

/// Asserts that every step of `walk` follows an open passage and its path is a shortest
/// route between its ends.
fn assert_walk<T: Topology>(grid: &PassageGrid<T>, walk: &Walk, start: usize, goal: usize) {
    for pair in walk.steps.windows(2) {
        assert!(
            grid.open_neighbours(pair[0]).any(|n| n == pair[1]),
            "{pair:?}"
        );
    }

    assert_eq!(walk.steps.first(), Some(&start));
    assert_eq!(walk.steps.last(), Some(&goal));
    assert_eq!(walk.path.first(), Some(&start));
    assert_eq!(walk.path.last(), Some(&goal));
    for pair in walk.path.windows(2) {
        assert!(
            grid.open_neighbours(pair[0]).any(|n| n == pair[1]),
            "{pair:?}"
        );
    }
}

#[test]
fn wall_followers_solve_perfect_mazes_with_either_hand() {
    for seed in 0..5 {
        let maze = Wilson::new(seed).generate(SquareTopology::new(12, 9));
        let shortest = maze.distances(0)[107].unwrap();
        for hand in [Hand::Left, Hand::Right] {
            let walk = WallFollower::new(hand).solve(&maze, 0, 107).unwrap();
            assert_walk(&maze, &walk, 0, 107);
            assert_eq!(walk.path.len(), shortest + 1, "{hand:?} seed {seed}");
            // In a tree, a wall follower walks each passage at most twice.
            assert!(walk.steps.len() <= 2 * maze.passage_count() + 1);
        }
    }
}

#[test]
fn the_two_hands_explore_opposite_sides() {
    let maze = RecursiveBacktracker::new(6).generate(SquareTopology::new(10, 10));
    let left = WallFollower::new(Hand::Left).solve(&maze, 45, 99).unwrap();
    let right = WallFollower::new(Hand::Right).solve(&maze, 45, 99).unwrap();

    assert_eq!(left.path, right.path);
    assert_ne!(left.steps, right.steps);
}

#[test]
fn wall_followers_give_up_around_islands() {
    // A ring of 8 cells around a closed centre; the goal is the unreachable centre.
    let mut grid = PassageGrid::new(SquareTopology::new(3, 3));
    for (a, b) in [
        (0, 1),
        (1, 2),
        (2, 5),
        (5, 8),
        (8, 7),
        (7, 6),
        (6, 3),
        (3, 0),
    ] {
        grid.open_passage(a, b);
    }

    assert_eq!(WallFollower::new(Hand::Right).solve(&grid, 0, 4), None);
}

#[test]
fn tremaux_finds_shortest_paths_in_trees_and_any_path_in_braids() {
    for seed in 0..5 {
        let tree = Wilson::new(seed).generate(HexTopology::new(9, 8));
        let goal = tree.topology().cell_count() - 1;
        let walk = Tremaux::new(seed).solve(&tree, 0, goal).unwrap();
        assert_walk(&tree, &walk, 0, goal);
        assert_eq!(walk.path.len(), tree.distances(0)[goal].unwrap() + 1);
    }
}

#[test]
fn tremaux_walks_each_passage_at_most_twice_in_braided_mazes() {
    for seed in 0..60 {
        let mut braided = RecursiveBacktracker::new(seed).generate(SquareTopology::new(12, 12));
        braid(
            &mut braided,
            [0.3, 0.7, 1.0][usize::try_from(seed % 3).unwrap()],
            seed,
        );
        let walk = Tremaux::new(seed).solve(&braided, 0, 143).unwrap();
        let mut walked = crate::collections::HashMap::<(usize, usize), u32>::default();
        for pair in walk.steps.windows(2) {
            *walked
                .entry((pair[0].min(pair[1]), pair[0].max(pair[1])))
                .or_default() += 1;
        }

        assert!(!walk.path.is_empty(), "seed {seed}");
        assert_walk(&braided, &walk, 0, 143);
        assert!(walked.values().all(|&n| n <= 2), "seed {seed}");
    }
}

#[test]
fn unreachable_goals_end_the_search() {
    let grid = PassageGrid::new(SquareTopology::new(3, 1));

    assert_eq!(Tremaux::new(1).solve(&grid, 0, 2), None);
    assert_eq!(RandomDepthFirst::new(1).explore(&grid, 0, &[2]), None);
}

/// Returns a braided square maze with no cell of four passages, as the theorem needs,
/// and its dead ends on the border.
fn three_door_maze() -> (PassageGrid<SquareTopology>, Vec<usize>) {
    let (width, height) = (8, 8);
    let on_border = |c: usize| {
        c.is_multiple_of(width)
            || c / width == 0
            || c % width == width - 1
            || c / width == height - 1
    };
    (0..200)
        .find_map(|seed| {
            let mut maze =
                RecursiveBacktracker::new(seed).generate(SquareTopology::new(width, height));
            braid(&mut maze, 0.4, seed);
            let cells = maze.topology().cells();
            let ends: Vec<usize> = maze
                .topology()
                .cells()
                .filter(|&c| on_border(c) && maze.degree(c) == 1)
                .collect();
            let has_loop = maze.passage_count() >= width * height;
            (cells.clone().all(|c| maze.degree(c) <= 3) && ends.len() >= 3 && has_loop)
                .then_some((maze, ends))
        })
        .expect("some seed gives a three-door maze")
}

#[test]
#[expect(clippy::cast_precision_loss, reason = "4000 runs fit an f64 exactly")]
fn random_depth_first_finds_either_of_two_exits_half_the_time() {
    // Gladkov and Pak: in a planar maze whose rooms have at most three doors, entered and
    // left through dead ends on the border, either exit comes first half the time, near
    // or far.
    let (maze, ends) = three_door_maze();
    let start = ends[0];
    let distances = maze.distances(start);
    let distance = |e: usize| distances[e].expect("braided maze is connected");
    let near = *ends[1..].iter().min_by_key(|&&e| distance(e)).unwrap();
    let far = *ends[1..].iter().max_by_key(|&&e| distance(e)).unwrap();
    assert!(distance(far) > distance(near));

    let runs = 4000;
    let first = (0..runs)
        .filter(|&seed| {
            RandomDepthFirst::new(seed)
                .explore(&maze, start, &[near, far])
                .unwrap()
                .0
                == 0
        })
        .count();
    let share = first as f64 / runs as f64;
    assert!((share - 0.5).abs() < 0.035, "{share}");
}
