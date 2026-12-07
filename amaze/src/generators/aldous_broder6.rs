//! The Aldous-Broder algorithm on the hexagonal wall grid.

use crate::generators::generic::adapters::wall_grid_generator;
use crate::wall6_grid::Wall6Grid;

wall_grid_generator! {
    /// The Aldous-Broder algorithm on a [`Wall6Grid`]; see [`crate::generators::AldousBroder`].
    AldousBroder6 wraps AldousBroder via build_hex and run_hex,
    trait MazeGenerator6D -> Wall6Grid, HexGenerationSteps,
    name "hex-aldous-broder", description "Aldous-Broder algorithm for hexagonal grids producing uniform spanning trees"
}
