//! The binary-tree algorithm on the square wall grid.

use crate::generators::{
    GenerationStep, GenerationSteps, GenerationVisitor, MazeGenerator2D, VecGenerationVisitor,
};
use crate::grid_coord_2d::GridCoord2D;
use crate::prelude_alloc::*;
use crate::wall4_grid::Wall4Grid;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

/// Binary-tree maze generator on a [`Wall4Grid`].
///
/// Each cell opens a passage to the north or to the east, chosen at random. The maze has
/// open corridors along the north row and the east column, and a diagonal bias.
pub struct BinaryTree4 {
    /// Seed of the random number generator. Every value, `0` included, is valid.
    rng_seed: u64,
}

#[cfg(feature = "std")]
impl Default for BinaryTree4 {
    fn default() -> Self {
        Self::new_random()
    }
}

impl BinaryTree4 {
    /// Generates a maze of `width` × `height` cells and records the steps of the run.
    ///
    /// A zero width or height gives an empty grid and only [`GenerationStep::Complete`].
    fn generate_with_steps(&self, width: usize, height: usize) -> (Wall4Grid, Vec<GenerationStep>) {
        let mut grid = Wall4Grid::new(width, height);
        let mut visitor = VecGenerationVisitor::default();
        if width == 0 || height == 0 {
            visitor.on_step(&GenerationStep::Complete);
            return (grid, visitor.into_steps());
        }

        let mut rng = StdRng::seed_from_u64(self.rng_seed);
        for y in 0..height {
            for x in 0..width {
                let cell = GridCoord2D::new(x, y);
                visitor.on_step(&GenerationStep::Visit { cell });
                let can_north = y > 0;
                let can_east = x + 1 < width;

                let target = match (can_north, can_east) {
                    (true, true) => {
                        if rng.random_bool(0.5) {
                            Some(GridCoord2D::new(x, y - 1))
                        } else {
                            Some(GridCoord2D::new(x + 1, y))
                        }
                    }
                    (true, false) => Some(GridCoord2D::new(x, y - 1)),
                    (false, true) => Some(GridCoord2D::new(x + 1, y)),
                    (false, false) => None,
                };

                if let Some(next) = target {
                    grid.remove_wall_between(cell, next);
                    visitor.on_step(&GenerationStep::Carve {
                        from: cell,
                        to: next,
                    });
                }
            }
        }

        visitor.on_step(&GenerationStep::Complete);
        (grid, visitor.into_steps())
    }
}

impl MazeGenerator2D for BinaryTree4 {
    fn new_from_seed(rng_seed: u64) -> Self {
        Self { rng_seed }
    }

    fn generate(&self, width: usize, height: usize) -> Wall4Grid {
        self.generate_with_steps(width, height).0
    }

    fn generate_steps(&self, width: usize, height: usize) -> GenerationSteps {
        GenerationSteps::new(self.generate_with_steps(width, height).1)
    }

    fn name(&self) -> &'static str {
        "binary-tree"
    }

    fn description(&self) -> &'static str {
        "Very fast simple generator with directional bias"
    }
}
