//! Logic puzzles built on mazes, checked for a unique solution with
//! [`constraint-search`](https://sunsided.github.io/planning-and-search/crates/constraint-search/).

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use crate::generators::{MazeGenerator, Wilson};
use crate::labyrinth::unicursal;
use crate::topology::{PassageGrid, SquareTopology, Topology};
use constraint_search::{AllDifferent, Count, Domain, Model, Solver, Stats, Table};
use rand::SeedableRng;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;

/// The most cells a puzzle may have: one bit of a `u128` domain per cell.
pub const MAX_CELLS: usize = 128;

/// The most search nodes one uniqueness proof may explore while clues are removed; a clue
/// whose removal takes longer to prove safe stays.
const PROOF_BUDGET: u64 = 300;

/// The most search nodes all proofs of one [`NumberPath::generate`] may explore together; a
/// node costs up to about a millisecond, so this keeps generation near a second.
const GENERATION_BUDGET: u64 = 800;

/// A number-path puzzle (known as Numbrix or Hidato on a square grid): write `1` to
/// `width × height` into the grid so that consecutive numbers are orthogonal neighbours.
/// Some numbers are given as clues, and exactly one way to fill in the rest exists.
///
/// The hidden path is the unicursal labyrinth of a random perfect maze, which threads
/// every cell; clues are removed in random order while the solver still proves the
/// solution unique, so every remaining clue is needed, or its removal could not be proven
/// safe within the search budget: at most 300 search nodes per clue and 800 in all.
///
/// Needs the `puzzles` feature.
///
/// # Examples
///
/// ```
/// use amaze::puzzle::NumberPath;
///
/// let puzzle = NumberPath::generate(4, 3, 7).expect("12 × 2 × 2 cells fit");
/// assert_eq!((puzzle.width(), puzzle.height()), (8, 6));
/// assert!(puzzle.clue_count() < 48);
/// assert_eq!(NumberPath::solve(puzzle.width(), puzzle.height(), puzzle.clues()), Some(puzzle.solution().to_vec()));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumberPath {
    /// Width in cells.
    width: usize,
    /// Height in cells.
    height: usize,
    /// The number of every cell, row by row, from 1.
    solution: Vec<u32>,
    /// The given numbers, row by row; `None` where the player fills in.
    clues: Vec<Option<u32>>,
    /// Search effort of the final uniqueness proof: nodes explored.
    effort: u64,
}

impl NumberPath {
    /// Generates a puzzle on the grid that a `maze_width × maze_height` maze doubles to,
    /// `2 · maze_width` by `2 · maze_height` cells. `None` when that grid is empty or has
    /// more than [`MAX_CELLS`] cells.
    #[must_use]
    pub fn generate(maze_width: usize, maze_height: usize, seed: u64) -> Option<Self> {
        let (width, height) = (maze_width.checked_mul(2)?, maze_height.checked_mul(2)?);
        if !(1..=MAX_CELLS).contains(&width.checked_mul(height)?) {
            return None;
        }

        let maze = Wilson::new(seed).generate(SquareTopology::new(maze_width, maze_height));
        let solution = numbering(&unicursal(&maze));
        let mut clues: Vec<Option<u32>> = solution.iter().copied().map(Some).collect();
        let mut order: Vec<usize> = (0..clues.len()).collect();
        order.shuffle(&mut StdRng::seed_from_u64(seed));
        let mut spent = 0;
        for cell in order {
            let budget = PROOF_BUDGET.min(GENERATION_BUDGET.saturating_sub(spent));
            if budget == 0 {
                break;
            }

            let clue = clues[cell].take();
            let (outcome, stats) = count(width, height, &clues, 2, budget);
            spent += stats.nodes;
            if outcome != Count::Exact(1) {
                clues[cell] = clue;
            }
        }

        // The clues left were proven unique within `PROOF_BUDGET`, so this proof finishes.
        let effort = count(width, height, &clues, 2, PROOF_BUDGET).1.nodes;

        Some(Self {
            width,
            height,
            solution,
            clues,
            effort,
        })
    }

    /// Returns the only solution of a puzzle `width × height` cells large with the given
    /// clues, row by row, or `None` when it has none or several, or more than
    /// [`MAX_CELLS`] cells.
    #[must_use]
    pub fn solve(width: usize, height: usize, clues: &[Option<u32>]) -> Option<Vec<u32>> {
        let cells = width.checked_mul(height)?;
        if cells > MAX_CELLS || clues.len() != cells {
            return None;
        }

        let (model, _) = model(width, height, clues)?;
        if Solver::new(&model).count(2, |_: &Stats| false).outcome != Count::Exact(1) {
            return None;
        }

        let report = Solver::new(&model).solve(|_: &Stats| false);
        let constraint_search::Outcome::Solved(positions) = report.outcome else {
            return None;
        };

        let mut numbers = vec![0; width * height];
        for (number, &cell) in (1..).zip(&positions) {
            let slot = numbers.get_mut(usize::try_from(cell).ok()?)?;
            if *slot != 0 {
                return None;
            }

            *slot = number;
        }

        Some(numbers)
    }

    /// Returns the width in cells.
    #[must_use]
    pub const fn width(&self) -> usize {
        self.width
    }

    /// Returns the height in cells.
    #[must_use]
    pub const fn height(&self) -> usize {
        self.height
    }

    /// Returns the given numbers, row by row; `None` where the player fills in.
    #[must_use]
    pub fn clues(&self) -> &[Option<u32>] {
        &self.clues
    }

    /// Returns how many numbers are given.
    #[must_use]
    pub fn clue_count(&self) -> usize {
        self.clues.iter().flatten().count()
    }

    /// Returns the solution, row by row.
    #[must_use]
    pub fn solution(&self) -> &[u32] {
        &self.solution
    }

    /// Returns a difficulty measure: the search nodes the solver needed to prove the
    /// solution unique. Fewer clues and longer stretches between them raise it.
    #[must_use]
    pub const fn effort(&self) -> u64 {
        self.effort
    }
}

/// Returns the position of every cell along the single cycle of `labyrinth`, from 1,
/// starting at cell 0 and leaving it towards its lower-numbered neighbour.
fn numbering(labyrinth: &PassageGrid<SquareTopology>) -> Vec<u32> {
    let count = labyrinth.topology().cell_count();
    let mut numbers = vec![0; count];
    let (mut previous, mut at) = (None, 0);
    for number in 1..=u32::try_from(count).expect("puzzles are small") {
        numbers[at] = number;
        let next = labyrinth
            .open_neighbours(at)
            .filter(|&n| Some(n) != previous)
            .min()
            .expect("every cell of a unicursal labyrinth has two passages");
        (previous, at) = (Some(at), next);
    }

    numbers
}

/// Counts the solutions of the puzzle up to `limit`, exploring at most `budget` search nodes,
/// with the search statistics; a contradiction in the clues counts as none, and a search the
/// budget cuts short as [`Count::AtLeast`].
fn count(
    width: usize,
    height: usize,
    clues: &[Option<u32>],
    limit: u64,
    budget: u64,
) -> (Count, Stats) {
    let Some((model, _)) = model(width, height, clues) else {
        return (Count::Exact(0), Stats::default());
    };
    let report = Solver::new(&model).count(limit, |stats: &Stats| stats.nodes >= budget);

    (report.outcome, report.stats)
}

/// Builds the model: one variable per number holding its cell, all different, each
/// next to the one after it, with clues fixing their cells. `None` when a clue is out of
/// range or given twice.
fn model(width: usize, height: usize, clues: &[Option<u32>]) -> Option<(Model<u128>, usize)> {
    let cells = width.checked_mul(height)?;
    let grid = SquareTopology::new(width, height);
    let mut fixed: Vec<Option<u32>> = vec![None; cells];
    for (cell, clue) in clues.iter().enumerate() {
        if let Some(number) = *clue {
            let slot = fixed.get_mut(usize::try_from(number).ok()?.checked_sub(1)?)?;
            if slot.is_some() {
                return None;
            }

            *slot = Some(u32::try_from(cell).ok()?);
        }
    }

    let range = u32::try_from(cells).ok()?;
    let mut model = Model::<u128>::new();
    let vars: Vec<_> = fixed
        .iter()
        .map(|cell| model.add_var(cell.map_or_else(|| u128::range(range), u128::singleton)))
        .collect();
    let adjacent: Vec<[u32; 2]> = grid
        .cells()
        .flat_map(|a| grid.neighbours(a).map(move |b| [a, b]).collect::<Vec<_>>())
        .map(|[a, b]| {
            [
                u32::try_from(a).unwrap_or(u32::MAX),
                u32::try_from(b).unwrap_or(u32::MAX),
            ]
        })
        .collect();
    model.add(AllDifferent::new(vars.iter().copied()));
    for pair in vars.windows(2) {
        model.add(Table::new([pair[0], pair[1]], adjacent.iter()));
    }

    Some((model, cells))
}
