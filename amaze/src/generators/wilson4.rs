//! Wilson's algorithm on the square wall grid.

use crate::generators::generic::adapters::wall_grid_generator;
use crate::wall4_grid::Wall4Grid;

wall_grid_generator! {
    /// Wilson's algorithm on a [`Wall4Grid`]; see [`crate::generators::Wilson`].
    Wilson4 wraps Wilson via build_square and run_square,
    trait MazeGenerator2D -> Wall4Grid, GenerationSteps,
    name "wilson", description "Unbiased loop-erased random walk spanning tree generator"
}
