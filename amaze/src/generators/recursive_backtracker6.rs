//! Recursive backtracking on the hexagonal wall grid.

use crate::generators::generic::adapters::wall_grid_generator;
use crate::wall6_grid::Wall6Grid;

wall_grid_generator! {
    /// Recursive backtracking on a [`Wall6Grid`]; see [`crate::generators::RecursiveBacktracker`].
    RecursiveBacktracker6 wraps RecursiveBacktracker via build_hex and run_hex,
    trait MazeGenerator6D -> Wall6Grid, HexGenerationSteps,
    name "hex-recursive-backtracker", description "Depth-first backtracking generator for hexagonal grids creating long corridors"
}
