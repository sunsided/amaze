//! Recursive backtracking on the square wall grid.

use crate::generators::generic::adapters::wall_grid_generator;
use crate::wall4_grid::Wall4Grid;

wall_grid_generator! {
    /// Recursive backtracking on a [`Wall4Grid`]; see [`crate::generators::RecursiveBacktracker`].
    RecursiveBacktracker4 wraps RecursiveBacktracker via build_square and run_square,
    trait MazeGenerator2D -> Wall4Grid, GenerationSteps,
    name "recursive-backtracker", description "Depth-first backtracking generator that creates long corridors"
}
