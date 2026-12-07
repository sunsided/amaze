//! Randomised Kruskal's algorithm on the square wall grid.

use crate::generators::generic::adapters::wall_grid_generator;
use crate::wall4_grid::Wall4Grid;

wall_grid_generator! {
    /// Randomised Kruskal's algorithm on a [`Wall4Grid`]; see [`crate::generators::Kruskal`].
    Kruskal4 wraps Kruskal via build_square and run_square,
    trait MazeGenerator2D -> Wall4Grid, GenerationSteps,
    name "kruskal", description "Randomized Kruskal algorithm using union-find"
}
