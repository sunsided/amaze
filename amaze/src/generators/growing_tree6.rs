//! The growing tree algorithm on the hexagonal wall grid.

use crate::generators::generic::adapters::{build_hex, run_hex};
use crate::generators::{
    CellSelector, GrowingTree, HexGenerationSteps, MazeGenerator6D, NewestCell,
};
use crate::wall6_grid::Wall6Grid;

/// The growing tree algorithm on a [`Wall6Grid`]; see [`GrowingTree`].
#[derive(Debug, Clone, Copy)]
pub struct GrowingTree6<S: CellSelector = NewestCell> {
    /// Seed of the random number generator; never `0`.
    rng_seed: u64,
    /// Chooses which active cell to grow from.
    selector: S,
}

impl<S: CellSelector> GrowingTree6<S> {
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

impl<S: CellSelector + Clone> GrowingTree6<S> {
    /// Returns the generic generator this wrapper delegates to.
    #[must_use]
    pub fn generic(&self) -> GrowingTree<S> {
        GrowingTree::new(self.rng_seed, self.selector.clone())
    }

    /// Generates a maze of `width` × `height` cells.
    #[must_use]
    pub fn generate(&self, width: usize, height: usize) -> Wall6Grid {
        build_hex(&self.generic(), width, height)
    }

    /// Generates a maze of `width` × `height` cells and returns its steps.
    #[must_use]
    pub fn generate_steps(&self, width: usize, height: usize) -> HexGenerationSteps {
        HexGenerationSteps::new(run_hex(&self.generic(), width, height).1)
    }
}

impl<S: CellSelector + Clone + Default> MazeGenerator6D for GrowingTree6<S> {
    fn new_random() -> Self {
        Self::with_selector(S::default())
    }

    fn new_from_seed(rng_seed: u64) -> Self {
        Self::new_from_seed_with_selector(rng_seed, S::default())
    }

    fn generate(&self, width: usize, height: usize) -> Wall6Grid {
        GrowingTree6::generate(self, width, height)
    }

    fn generate_steps(&self, width: usize, height: usize) -> HexGenerationSteps {
        GrowingTree6::generate_steps(self, width, height)
    }

    fn name(&self) -> &'static str {
        "hex-growing-tree"
    }

    fn description(&self) -> &'static str {
        "Growing tree maze generator for hexagonal grids with configurable frontier selection"
    }
}
