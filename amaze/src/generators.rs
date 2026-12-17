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
pub enum GenerationStep {
    Visit { cell: GridCoord2D },
    Carve { from: GridCoord2D, to: GridCoord2D },
    Backtrack { to: GridCoord2D },
    AddToFrontier { cell: GridCoord2D },
    Complete,
}

pub trait GenerationVisitor {
    fn on_step(&mut self, step: &GenerationStep);
}

#[derive(Default)]
pub struct VecGenerationVisitor {
    steps: Vec<GenerationStep>,
}

impl VecGenerationVisitor {
    pub fn into_steps(self) -> Vec<GenerationStep> {
        self.steps
    }
}

impl GenerationVisitor for VecGenerationVisitor {
    fn on_step(&mut self, step: &GenerationStep) {
        self.steps.push(step.clone());
    }
}

pub struct GenerationSteps {
    inner: alloc::vec::IntoIter<GenerationStep>,
}

impl GenerationSteps {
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

pub trait MazeGenerator2D {
    /// Creates a generator seeded from the operating system's entropy source.
    #[cfg(feature = "std")]
    fn new_random() -> Self
    where
        Self: Sized,
    {
        Self::new_from_seed(rand::random())
    }
    fn new_from_seed(rng_seed: u64) -> Self
    where
        Self: Sized;
    fn generate(&self, width: usize, height: usize) -> Wall4Grid;

    fn generate_steps(&self, width: usize, height: usize) -> GenerationSteps {
        let _ = self.generate(width, height);
        GenerationSteps::new(vec![GenerationStep::Complete])
    }

    fn name(&self) -> &'static str {
        "unknown"
    }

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
pub enum HexGenerationStep {
    Visit { cell: HexCoord },
    Carve { from: HexCoord, to: HexCoord },
    Backtrack { to: HexCoord },
    AddToFrontier { cell: HexCoord },
    Complete,
}

#[cfg(any(
    feature = "generator-hex-recursive-backtracker",
    feature = "generator-hex-growing-tree",
    feature = "generator-hex-aldous-broder",
))]
pub trait HexGenerationVisitor {
    fn on_step(&mut self, step: &HexGenerationStep);
}

#[cfg(any(
    feature = "generator-hex-recursive-backtracker",
    feature = "generator-hex-growing-tree",
    feature = "generator-hex-aldous-broder",
))]
#[derive(Default)]
pub struct VecHexGenerationVisitor {
    steps: Vec<HexGenerationStep>,
}

#[cfg(any(
    feature = "generator-hex-recursive-backtracker",
    feature = "generator-hex-growing-tree",
    feature = "generator-hex-aldous-broder",
))]
impl VecHexGenerationVisitor {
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
pub struct HexGenerationSteps {
    inner: alloc::vec::IntoIter<HexGenerationStep>,
}

#[cfg(any(
    feature = "generator-hex-recursive-backtracker",
    feature = "generator-hex-growing-tree",
    feature = "generator-hex-aldous-broder",
))]
impl HexGenerationSteps {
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
pub trait MazeGenerator6D {
    /// Creates a generator seeded from the operating system's entropy source.
    #[cfg(feature = "std")]
    fn new_random() -> Self
    where
        Self: Sized,
    {
        Self::new_from_seed(rand::random())
    }
    fn new_from_seed(rng_seed: u64) -> Self
    where
        Self: Sized;
    fn generate(&self, width: usize, height: usize) -> Wall6Grid;

    fn generate_steps(&self, width: usize, height: usize) -> HexGenerationSteps {
        let _ = self.generate(width, height);
        HexGenerationSteps::new(vec![HexGenerationStep::Complete])
    }

    fn name(&self) -> &'static str {
        "unknown"
    }

    fn description(&self) -> &'static str {
        "hex maze generator"
    }
}
