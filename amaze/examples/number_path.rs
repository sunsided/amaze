//! Prints a number-path puzzle and its solution.
//!
//! Run with `cargo run -p amaze --example number_path --features puzzles --release`.

use amaze::puzzle::NumberPath;

/// Generates a puzzle from a 4 × 4 maze and prints the clues, then the solution.
fn main() {
    let seed = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    let puzzle = NumberPath::generate(4, 4, seed).expect("an 8 × 8 grid fits");
    let width = puzzle.width();
    println!(
        "Write 1 to {} so that consecutive numbers touch ({} clues, effort {}):\n",
        width * puzzle.height(),
        puzzle.clue_count(),
        puzzle.effort()
    );
    for row in puzzle.clues().chunks(width) {
        let cells: Vec<String> = row
            .iter()
            .map(|clue| clue.map_or_else(|| " .".to_owned(), |n| format!("{n:>2}")))
            .collect();
        println!("  {}", cells.join(" "));
    }

    println!("\nSolution:\n");
    for row in puzzle.solution().chunks(width) {
        let cells: Vec<String> = row.iter().map(|n| format!("{n:>2}")).collect();
        println!("  {}", cells.join(" "));
    }
}
