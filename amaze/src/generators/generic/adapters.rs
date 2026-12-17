//! Runs generic generators on the square and hex wall grids.
//!
//! The grid-specific `*4` and `*6` generator types keep their public API by delegating to a
//! [`MazeGenerator`] here and translating cell ids back to grid coordinates.

use super::{CellStep, MazeGenerator};
use crate::generators::GenerationStep;
use crate::prelude_alloc::*;
use crate::topology::SquareTopology;
use crate::wall4_grid::Wall4Grid;

/// Generates a square maze with `generator`, without recording steps.
pub(crate) fn build_square<G: MazeGenerator>(
    generator: &G,
    width: usize,
    height: usize,
) -> Wall4Grid {
    Wall4Grid::from(&generator.generate(SquareTopology::new(width, height)))
}

/// Generates a square maze with `generator` and returns it with its steps in grid
/// coordinates.
pub(crate) fn run_square<G: MazeGenerator>(
    generator: &G,
    width: usize,
    height: usize,
) -> (Wall4Grid, Vec<GenerationStep>) {
    let topology = SquareTopology::new(width, height);
    let (grid, steps) = generator.generate_steps(topology);
    let steps = steps
        .into_iter()
        .map(|step| square_step(&topology, step))
        .collect();

    (Wall4Grid::from(&grid), steps)
}

/// Translates a [`CellStep`] on a [`SquareTopology`] into a [`GenerationStep`].
fn square_step(topology: &SquareTopology, step: CellStep) -> GenerationStep {
    let coord = |cell| topology.coord(cell);

    match step {
        CellStep::Visit { cell } => GenerationStep::Visit { cell: coord(cell) },
        CellStep::Carve { from, to } => GenerationStep::Carve {
            from: coord(from),
            to: coord(to),
        },
        CellStep::Backtrack { to } => GenerationStep::Backtrack { to: coord(to) },
        CellStep::AddToFrontier { cell } => GenerationStep::AddToFrontier { cell: coord(cell) },
        CellStep::Complete => GenerationStep::Complete,
    }
}

/// Translations to the hexagonal wall grid, compiled when any hex generator is enabled.
#[cfg(any(
    feature = "generator-hex-recursive-backtracker",
    feature = "generator-hex-growing-tree",
    feature = "generator-hex-aldous-broder",
))]
mod hex {
    use super::{CellStep, MazeGenerator};
    use crate::generators::HexGenerationStep;
    use crate::prelude_alloc::*;
    use crate::topology::HexTopology;
    use crate::wall6_grid::Wall6Grid;

    /// Generates a hex maze with `generator`, without recording steps.
    pub(crate) fn build_hex<G: MazeGenerator>(
        generator: &G,
        width: usize,
        height: usize,
    ) -> Wall6Grid {
        Wall6Grid::from(&generator.generate(HexTopology::new(width, height)))
    }

    /// Generates a hex maze with `generator` and returns it with its steps in axial
    /// coordinates.
    pub(crate) fn run_hex<G: MazeGenerator>(
        generator: &G,
        width: usize,
        height: usize,
    ) -> (Wall6Grid, Vec<HexGenerationStep>) {
        let topology = HexTopology::new(width, height);
        let (grid, steps) = generator.generate_steps(topology);
        let steps = steps
            .into_iter()
            .map(|step| hex_step(&topology, step))
            .collect();

        (Wall6Grid::from(&grid), steps)
    }

    /// Translates a [`CellStep`] on a [`HexTopology`] into a [`HexGenerationStep`].
    fn hex_step(topology: &HexTopology, step: CellStep) -> HexGenerationStep {
        let coord = |cell| topology.coord(cell);

        match step {
            CellStep::Visit { cell } => HexGenerationStep::Visit { cell: coord(cell) },
            CellStep::Carve { from, to } => HexGenerationStep::Carve {
                from: coord(from),
                to: coord(to),
            },
            CellStep::Backtrack { to } => HexGenerationStep::Backtrack { to: coord(to) },
            CellStep::AddToFrontier { cell } => {
                HexGenerationStep::AddToFrontier { cell: coord(cell) }
            }
            CellStep::Complete => HexGenerationStep::Complete,
        }
    }
}

#[cfg(any(
    feature = "generator-hex-recursive-backtracker",
    feature = "generator-hex-growing-tree",
    feature = "generator-hex-aldous-broder",
))]
pub(crate) use hex::{build_hex, run_hex};

/// Defines a grid-specific wrapper around a seeded generic generator.
///
/// The wrapper keeps the historic API of the `*4` and `*6` types: `generate` and
/// `generate_steps` take a width and height.
macro_rules! wall_grid_generator {
    (
        $(#[$meta:meta])*
        $name:ident wraps $generic:ident via $build:ident and $run:ident,
        trait $trait:ident -> $grid:ty, $steps:ident,
        name $label:literal, description $text:literal
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct $name {
            /// Seed of the random number generator; never `0`.
            rng_seed: u64,
        }

        #[cfg(feature = "std")]
        impl Default for $name {
            fn default() -> Self {
                Self::new_random()
            }
        }

        impl $name {
            #[cfg(feature = "std")]
            /// Creates a generator with a random seed.
            #[must_use]
            pub fn new_random() -> Self {
                Self {
                    rng_seed: rand::random(),
                }
            }

            /// Creates a deterministic generator: the same seed, including `0`, gives the same maze.
            #[must_use]
            pub fn new_from_seed(rng_seed: u64) -> Self {
                Self { rng_seed }
            }

            /// Generates a maze of `width` × `height` cells.
            #[must_use]
            pub fn generate(&self, width: usize, height: usize) -> $grid {
                $crate::generators::generic::adapters::$build(&self.generic(), width, height)
            }

            /// Generates a maze of `width` × `height` cells and returns its steps.
            #[must_use]
            pub fn generate_steps(&self, width: usize, height: usize) -> $crate::generators::$steps {
                let (_, steps) =
                    $crate::generators::generic::adapters::$run(&self.generic(), width, height);

                $crate::generators::$steps::new(steps)
            }

            /// Returns the generic generator this wrapper delegates to.
            #[must_use]
            pub const fn generic(&self) -> $crate::generators::$generic {
                $crate::generators::$generic::new(self.rng_seed)
            }
        }

        impl $crate::generators::$trait for $name {
            #[cfg(feature = "std")]
            fn new_random() -> Self {
                $name::new_random()
            }

            fn new_from_seed(rng_seed: u64) -> Self {
                $name::new_from_seed(rng_seed)
            }

            fn generate(&self, width: usize, height: usize) -> $grid {
                $name::generate(self, width, height)
            }

            fn generate_steps(&self, width: usize, height: usize) -> $crate::generators::$steps {
                $name::generate_steps(self, width, height)
            }

            fn name(&self) -> &'static str {
                $label
            }

            fn description(&self) -> &'static str {
                $text
            }
        }
    };
}

pub(crate) use wall_grid_generator;
