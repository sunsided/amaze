//! Houston's Aldous-Broder and Wilson hybrid on the square wall grid.

use crate::generators::generic::adapters::wall_grid_generator;
use crate::wall4_grid::Wall4Grid;

wall_grid_generator! {
    /// Houston's hybrid on a [`Wall4Grid`]; see [`crate::generators::Houston`].
    Houston4 wraps Houston via build_square and run_square,
    trait MazeGenerator2D -> Wall4Grid, GenerationSteps,
    name "houston", description "Aldous-Broder until a third is carved, then Wilson's algorithm"
}
