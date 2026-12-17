//! Maze generation algorithms for rectangular 4-connected grids.
//!
//! Algorithms are organized around the [`MazeGenerator2D`] trait, which supports
//! full generation and step-by-step event streams for animation.

use crate::prelude_alloc::*;
mod aldous_broder4;
#[cfg(feature = "generator-binary-tree")]
mod binary_tree4;
mod cell_selector;
#[cfg(feature = "generator-eller")]
mod eller4;
mod fractal;
mod generic;
#[cfg(feature = "generator-growing-tree")]
mod growing_tree4;
pub(crate) mod helpers;
mod houston4;
#[cfg(feature = "generator-hunt-and-kill")]
mod hunt_and_kill4;
#[cfg(feature = "generator-kruskal")]
mod kruskal4;
#[cfg(feature = "generator-prim")]
mod prim4;
mod recursive_backtracker4;
mod rooms;
#[cfg(feature = "generator-sidewinder")]
mod sidewinder4;
#[cfg(feature = "generator-wilson")]
mod wilson4;

#[cfg(feature = "generator-hex-aldous-broder")]
mod aldous_broder6;
#[cfg(feature = "generator-hex-growing-tree")]
mod growing_tree6;
#[cfg(feature = "generator-hex-recursive-backtracker")]
mod recursive_backtracker6;

use crate::grid_coord_2d::GridCoord2D;
use crate::wall4_grid::Wall4Grid;
#[cfg(feature = "generator-hex-aldous-broder")]
pub use aldous_broder6::AldousBroder6;
#[cfg(feature = "generator-hex-growing-tree")]
pub use growing_tree6::GrowingTree6;
#[cfg(feature = "generator-hex-recursive-backtracker")]
pub use recursive_backtracker6::RecursiveBacktracker6;

pub use aldous_broder4::AldousBroder4;
#[cfg(feature = "generator-binary-tree")]
pub use binary_tree4::BinaryTree4;
pub use cell_selector::{CellSelector, MixedCell, NewestCell, OldestCell, RandomCell};
#[cfg(feature = "generator-eller")]
pub use eller4::Eller4;
pub use fractal::FractalMaze;
pub use generic::{
    AldousBroder, BlobbyDivision, CellStep, CellVisitor, EdgeWeights, FastForwardAldousBroder,
    GrowingTree, Houston, HuntAndKill, Kruskal, LiveOriginShift, MazeGenerator, OriginShift, Prim,
    RecursiveBacktracker, RecursiveDivision, ReverseAldousBroder, Shift, SlotWeights, TruePrim,
    WeightedKruskal, Wilson,
};
#[cfg(feature = "generator-growing-tree")]
pub use growing_tree4::GrowingTree4;
pub use houston4::Houston4;
#[cfg(feature = "generator-hunt-and-kill")]
pub use hunt_and_kill4::HuntAndKill4;
#[cfg(feature = "generator-kruskal")]
pub use kruskal4::Kruskal4;
#[cfg(feature = "generator-prim")]
pub use prim4::Prim4;
pub use recursive_backtracker4::RecursiveBacktracker4;
pub use rooms::{RoomMaze, place_rooms};
#[cfg(feature = "generator-sidewinder")]
pub use sidewinder4::Sidewinder4;
#[cfg(feature = "generator-wilson")]
pub use wilson4::Wilson4;

#[cfg(any(
    feature = "generator-hex-recursive-backtracker",
    feature = "generator-hex-growing-tree",
    feature = "generator-hex-aldous-broder",
))]
use crate::hex_coord::HexCoord;
#[cfg(any(
    feature = "generator-hex-recursive-backtracker",
    feature = "generator-hex-growing-tree",
    feature = "generator-hex-aldous-broder",
))]
use crate::wall6_grid::Wall6Grid;

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// One event of a square-grid generator run, in grid coordinates.
///
/// A generator emits these events in order, so that a viewer can replay the run as an
/// animation. This is the square-grid form of [`CellStep`].
pub enum GenerationStep {
    /// The generator reached `cell` for the first time.
    Visit {
        /// The cell that the generator reached.
        cell: GridCoord2D,
    },
    /// The generator removed the wall between `from` and `to`.
    Carve {
        /// The cell on the side where the passage starts.
        from: GridCoord2D,
        /// The cell on the side where the passage ends.
        to: GridCoord2D,
    },
    /// The generator went back to `to` after a dead end.
    Backtrack {
        /// The cell from which the generator continues.
        to: GridCoord2D,
    },
    /// `cell` became a candidate for more carving.
    AddToFrontier {
        /// The new frontier cell.
        cell: GridCoord2D,
    },
    /// The run is finished. Always the last step.
    Complete,
}

/// Receives the [`GenerationStep`]s of a square-grid generator.
pub trait GenerationVisitor {
    /// Receives one step. The generator calls this once per step, in order.
    fn on_step(&mut self, step: &GenerationStep);
}

/// A [`GenerationVisitor`] that records every step in memory.
#[derive(Default)]
pub struct VecGenerationVisitor {
    /// The recorded steps, in the order received.
    steps: Vec<GenerationStep>,
}

impl VecGenerationVisitor {
    /// Consumes the visitor and returns the recorded steps, in the order received.
    #[must_use]
    pub fn into_steps(self) -> Vec<GenerationStep> {
        self.steps
    }
}

impl GenerationVisitor for VecGenerationVisitor {
    fn on_step(&mut self, step: &GenerationStep) {
        self.steps.push(step.clone());
    }
}

/// An iterator over the recorded [`GenerationStep`]s of one square-grid run.
pub struct GenerationSteps {
    /// The remaining steps.
    inner: alloc::vec::IntoIter<GenerationStep>,
}

impl GenerationSteps {
    /// Creates an iterator that yields `steps` in order.
    #[must_use]
    pub fn new(steps: Vec<GenerationStep>) -> Self {
        Self {
            inner: steps.into_iter(),
        }
    }
}

impl Iterator for GenerationSteps {
    type Item = GenerationStep;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next()
    }
}

/// A seeded maze generator for the square wall grid [`Wall4Grid`].
///
/// A generator with a given seed is deterministic: the same seed and size always give the
/// same maze and the same steps.
pub trait MazeGenerator2D {
    /// Creates a generator seeded from the operating system's entropy source.
    ///
    /// Each call gives a different seed, so the mazes are not reproducible. Use
    /// [`MazeGenerator2D::new_from_seed`] for reproducible mazes. Only available with the `std`
    /// feature.
    #[cfg(feature = "std")]
    #[must_use]
    fn new_random() -> Self
    where
        Self: Sized,
    {
        Self::new_from_seed(rand::random())
    }

    /// Creates a deterministic generator from `rng_seed`. Every seed, `0` included, is valid.
    fn new_from_seed(rng_seed: u64) -> Self
    where
        Self: Sized;

    /// Generates a perfect maze of `width` × `height` cells.
    fn generate(&self, width: usize, height: usize) -> Wall4Grid;

    /// Generates a maze of `width` × `height` cells and returns the steps of the run.
    ///
    /// The default implementation generates the maze, discards it and returns only
    /// [`GenerationStep::Complete`]. Generators that can record their steps override it.
    fn generate_steps(&self, width: usize, height: usize) -> GenerationSteps {
        let _ = self.generate(width, height);
        GenerationSteps::new(vec![GenerationStep::Complete])
    }

    /// Returns the short machine-readable name of the algorithm, for example
    /// `"recursive-backtracker"`.
    fn name(&self) -> &'static str {
        "unknown"
    }

    /// Returns a one-line human-readable description of the algorithm.
    fn description(&self) -> &'static str {
        "maze generator"
    }
}

#[cfg(any(
    feature = "generator-hex-recursive-backtracker",
    feature = "generator-hex-growing-tree",
    feature = "generator-hex-aldous-broder",
))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// One event of a hex-grid generator run, in axial coordinates.
///
/// This is the hex-grid form of [`CellStep`]. See [`GenerationStep`] for the square grid.
pub enum HexGenerationStep {
    /// The generator reached `cell` for the first time.
    Visit {
        /// The cell that the generator reached.
        cell: HexCoord,
    },
    /// The generator removed the wall between `from` and `to`.
    Carve {
        /// The cell on the side where the passage starts.
        from: HexCoord,
        /// The cell on the side where the passage ends.
        to: HexCoord,
    },
    /// The generator went back to `to` after a dead end.
    Backtrack {
        /// The cell from which the generator continues.
        to: HexCoord,
    },
    /// `cell` became a candidate for more carving.
    AddToFrontier {
        /// The new frontier cell.
        cell: HexCoord,
    },
    /// The run is finished. Always the last step.
    Complete,
}

#[cfg(any(
    feature = "generator-hex-recursive-backtracker",
    feature = "generator-hex-growing-tree",
    feature = "generator-hex-aldous-broder",
))]
/// Receives the [`HexGenerationStep`]s of a hex-grid generator.
pub trait HexGenerationVisitor {
    /// Receives one step. The generator calls this once per step, in order.
    fn on_step(&mut self, step: &HexGenerationStep);
}

#[cfg(any(
    feature = "generator-hex-recursive-backtracker",
    feature = "generator-hex-growing-tree",
    feature = "generator-hex-aldous-broder",
))]
/// A [`HexGenerationVisitor`] that records every step in memory.
#[derive(Default)]
pub struct VecHexGenerationVisitor {
    /// The recorded steps, in the order received.
    steps: Vec<HexGenerationStep>,
}

#[cfg(any(
    feature = "generator-hex-recursive-backtracker",
    feature = "generator-hex-growing-tree",
    feature = "generator-hex-aldous-broder",
))]
impl VecHexGenerationVisitor {
    /// Consumes the visitor and returns the recorded steps, in the order received.
    #[must_use]
    pub fn into_steps(self) -> Vec<HexGenerationStep> {
        self.steps
    }
}

#[cfg(any(
    feature = "generator-hex-recursive-backtracker",
    feature = "generator-hex-growing-tree",
    feature = "generator-hex-aldous-broder",
))]
impl HexGenerationVisitor for VecHexGenerationVisitor {
    fn on_step(&mut self, step: &HexGenerationStep) {
        self.steps.push(step.clone());
    }
}

#[cfg(any(
    feature = "generator-hex-recursive-backtracker",
    feature = "generator-hex-growing-tree",
    feature = "generator-hex-aldous-broder",
))]
/// An iterator over the recorded [`HexGenerationStep`]s of one hex-grid run.
pub struct HexGenerationSteps {
    /// The remaining steps.
    inner: alloc::vec::IntoIter<HexGenerationStep>,
}

#[cfg(any(
    feature = "generator-hex-recursive-backtracker",
    feature = "generator-hex-growing-tree",
    feature = "generator-hex-aldous-broder",
))]
impl HexGenerationSteps {
    /// Creates an iterator that yields `steps` in order.
    #[must_use]
    pub fn new(steps: Vec<HexGenerationStep>) -> Self {
        Self {
            inner: steps.into_iter(),
        }
    }
}

#[cfg(any(
    feature = "generator-hex-recursive-backtracker",
    feature = "generator-hex-growing-tree",
    feature = "generator-hex-aldous-broder",
))]
impl Iterator for HexGenerationSteps {
    type Item = HexGenerationStep;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next()
    }
}

#[cfg(any(
    feature = "generator-hex-recursive-backtracker",
    feature = "generator-hex-growing-tree",
    feature = "generator-hex-aldous-broder",
))]
/// A seeded maze generator for the hexagonal wall grid [`Wall6Grid`].
///
/// A generator with a given seed is deterministic: the same seed and size always give the
/// same maze and the same steps.
pub trait MazeGenerator6D {
    /// Creates a generator seeded from the operating system's entropy source.
    ///
    /// Each call gives a different seed, so the mazes are not reproducible. Use
    /// [`MazeGenerator6D::new_from_seed`] for reproducible mazes. Only available with the `std`
    /// feature.
    #[cfg(feature = "std")]
    #[must_use]
    fn new_random() -> Self
    where
        Self: Sized,
    {
        Self::new_from_seed(rand::random())
    }

    /// Creates a deterministic generator from `rng_seed`. Every seed, `0` included, is valid.
    fn new_from_seed(rng_seed: u64) -> Self
    where
        Self: Sized;

    /// Generates a perfect maze of `width` × `height` cells.
    fn generate(&self, width: usize, height: usize) -> Wall6Grid;

    /// Generates a maze of `width` × `height` cells and returns the steps of the run.
    ///
    /// The default implementation generates the maze, discards it and returns only
    /// [`HexGenerationStep::Complete`]. Generators that can record their steps override it.
    fn generate_steps(&self, width: usize, height: usize) -> HexGenerationSteps {
        let _ = self.generate(width, height);
        HexGenerationSteps::new(vec![HexGenerationStep::Complete])
    }

    /// Returns the short machine-readable name of the algorithm, for example
    /// `"recursive-backtracker"`.
    fn name(&self) -> &'static str {
        "unknown"
    }

    /// Returns a one-line human-readable description of the algorithm.
    fn description(&self) -> &'static str {
        "hex maze generator"
    }
}
