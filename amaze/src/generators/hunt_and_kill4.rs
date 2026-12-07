//! Hunt-and-kill on the square wall grid.

use crate::generators::generic::adapters::wall_grid_generator;
use crate::wall4_grid::Wall4Grid;

wall_grid_generator! {
    /// Hunt-and-kill on a [`Wall4Grid`]; see [`crate::generators::HuntAndKill`].
    HuntAndKill4 wraps HuntAndKill via build_square and run_square,
    trait MazeGenerator2D -> Wall4Grid, GenerationSteps,
    name "hunt-and-kill", description "Walk and hunt generator with no explicit recursion stack"
}
