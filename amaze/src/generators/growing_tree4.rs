//! The growing tree algorithm on the square wall grid.

use crate::generators::generic::adapters::{build_square, run_square};
use crate::generators::{CellSelector, GenerationSteps, GrowingTree, MazeGenerator2D, NewestCell};
use crate::wall4_grid::Wall4Grid;

/// The growing tree algorithm on a [`Wall4Grid`]; see [`GrowingTree`].
#[derive(Debug, Clone, Copy)]
pub struct GrowingTree4<S: CellSelector = NewestCell> {
    /// Seed of the random number generator; never `0`.
    rng_seed: u64,
    /// Chooses which active cell to grow from.
    selector: S,
}

impl<S: CellSelector> GrowingTree4<S> {
    /// Creates a generator with a random seed and the given selector.
    #[must_use]
    pub fn with_selector(selector: S) -> Self {
        Self {
            rng_seed: rand::random(),
            selector,
        }
    }

    /// Creates a deterministic generator; a seed of `0` picks a random seed instead.
    #[must_use]
    pub fn new_from_seed_with_selector(rng_seed: u64, selector: S) -> Self {
        let rng_seed = if rng_seed == 0 {
            rand::random()
        } else {
            rng_seed
        };

        Self { rng_seed, selector }
    }
}

impl<S: CellSelector + Clone> GrowingTree4<S> {
    /// Returns the generic generator this wrapper delegates to.
    #[must_use]
    pub fn generic(&self) -> GrowingTree<S> {
        GrowingTree::new(self.rng_seed, self.selector.clone())
    }

    /// Generates a maze of `width` × `height` cells.
    #[must_use]
    pub fn generate(&self, width: usize, height: usize) -> Wall4Grid {
        build_square(&self.generic(), width, height)
    }

    /// Generates a maze of `width` × `height` cells and returns its steps.
    #[must_use]
    pub fn generate_steps(&self, width: usize, height: usize) -> GenerationSteps {
        GenerationSteps::new(run_square(&self.generic(), width, height).1)
    }
}

impl<S: CellSelector + Clone + Default> MazeGenerator2D for GrowingTree4<S> {
    fn new_random() -> Self {
        Self::with_selector(S::default())
    }

    fn new_from_seed(rng_seed: u64) -> Self {
        Self::new_from_seed_with_selector(rng_seed, S::default())
    }

    fn generate(&self, width: usize, height: usize) -> Wall4Grid {
        GrowingTree4::generate(self, width, height)
    }

    fn generate_steps(&self, width: usize, height: usize) -> GenerationSteps {
        GrowingTree4::generate_steps(self, width, height)
    }

    fn name(&self) -> &'static str {
        "growing-tree"
    }

    fn description(&self) -> &'static str {
        "Growing tree maze generator with configurable frontier selection"
    }
}
