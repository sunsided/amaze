//! Tests of number-path puzzles.

use super::NumberPath;

#[test]
fn solutions_are_paths_through_every_cell() {
    for seed in 0..5 {
        let puzzle = NumberPath::generate(3, 3, seed).unwrap();
        let (w, solution) = (puzzle.width(), puzzle.solution());
        let mut cell_of = vec![0; solution.len()];
        for (cell, &n) in solution.iter().enumerate() {
            cell_of[n as usize - 1] = cell;
        }

        for pair in cell_of.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let (dx, dy) = ((a % w).abs_diff(b % w), (a / w).abs_diff(b / w));
            assert_eq!(dx + dy, 1, "seed {seed}");
        }
    }
}

#[test]
fn clues_give_a_unique_solution_and_none_is_spare() {
    let puzzle = NumberPath::generate(3, 3, 5).unwrap();
    let (w, h) = (puzzle.width(), puzzle.height());

    assert_eq!(
        NumberPath::solve(w, h, puzzle.clues()),
        Some(puzzle.solution().to_vec())
    );
    for cell in 0..w * h {
        if puzzle.clues()[cell].is_some() {
            let mut fewer = puzzle.clues().to_vec();
            fewer[cell] = None;
            assert_eq!(
                NumberPath::solve(w, h, &fewer),
                None,
                "clue at {cell} is spare"
            );
        }
    }

    assert!(puzzle.clue_count() < w * h / 2);
    assert!(puzzle.effort() > 0);
}

#[test]
fn bad_sizes_and_clues_are_rejected() {
    assert_eq!(NumberPath::generate(0, 3, 1), None);
    assert_eq!(NumberPath::generate(8, 9, 1).map(|p| p.width()), None);
    assert_eq!(
        NumberPath::solve(2, 2, &[Some(1), Some(1), None, None]),
        None
    );
    assert_eq!(NumberPath::solve(2, 2, &[Some(9), None, None, None]), None);
}

#[test]
fn same_seed_gives_same_puzzle() {
    assert_eq!(NumberPath::generate(4, 3, 2), NumberPath::generate(4, 3, 2));
}

#[test]
fn a_budget_cut_keeps_the_puzzle_unique() {
    // Seed 0 needed about 2,000 search nodes, over the budget, so some proofs are cut short.
    let puzzle = NumberPath::generate(4, 4, 0).unwrap();
    let (w, h) = (puzzle.width(), puzzle.height());

    assert_eq!(
        NumberPath::solve(w, h, puzzle.clues()),
        Some(puzzle.solution().to_vec())
    );
    assert!(puzzle.clue_count() < w * h / 2);
}
