//! The Aldous-Broder algorithm on the square wall grid.

use crate::generators::generic::adapters::wall_grid_generator;
use crate::wall4_grid::Wall4Grid;

wall_grid_generator! {
    /// The Aldous-Broder algorithm on a [`Wall4Grid`]; see [`crate::generators::AldousBroder`].
    AldousBroder4 wraps AldousBroder via build_square and run_square,
    trait MazeGenerator2D -> Wall4Grid, GenerationSteps,
    name "aldous-broder", description "Random walk that carves into every new cell; uniform spanning trees"
}
