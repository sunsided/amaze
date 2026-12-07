//! Simplified randomised Prim's algorithm on the square wall grid.

use crate::generators::generic::adapters::wall_grid_generator;
use crate::wall4_grid::Wall4Grid;

wall_grid_generator! {
    /// Simplified randomised Prim's algorithm on a [`Wall4Grid`]; see [`crate::generators::Prim`].
    Prim4 wraps Prim via build_square and run_square,
    trait MazeGenerator2D -> Wall4Grid, GenerationSteps,
    name "prim", description "Randomized Prim's algorithm producing mazes with many short corridors and branches"
}
