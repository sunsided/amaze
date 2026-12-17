//! Maze generators that work on every [`Topology`].
//!
//! Each generator carves passages into a [`PassageGrid`] using only the neighbour graph of
//! the topology, so the same code builds square, hexagonal and any future grid's mazes. The
//! grid-specific `*4` and `*6` generators delegate here through [`adapters`].
//!
//! ```mermaid
//! flowchart LR
//!     G[MazeGenerator::generate_with] --> C[carve]
//!     C -->|CellStep| V[CellVisitor]
//!     C --> P[PassageGrid]
//!     P -->|adapters| W4[Wall4Grid + GenerationStep]
//!     P -->|adapters| W6[Wall6Grid + HexGenerationStep]
//! ```

use crate::prelude_alloc::*;
pub(crate) mod adapters;
mod aldous_broder;
mod blobby_division;
mod division;
mod fast_forward;
mod forest;
mod growing_tree;
mod houston;
mod hunt_and_kill;
mod kruskal;
mod neighbours;
mod origin_shift;
mod prim;
mod recursive_backtracker;
mod recursive_division;
mod reverse_aldous_broder;
mod slot_weights;
mod true_prim;
mod weighted_kruskal;
mod weights;
mod wilson;

pub use aldous_broder::AldousBroder;
pub use blobby_division::BlobbyDivision;
pub use fast_forward::FastForwardAldousBroder;
pub use growing_tree::GrowingTree;
pub use houston::Houston;
pub use hunt_and_kill::HuntAndKill;
pub use kruskal::Kruskal;
pub use origin_shift::{LiveOriginShift, OriginShift, Shift};
pub use prim::Prim;
pub use recursive_backtracker::RecursiveBacktracker;
pub use recursive_division::RecursiveDivision;
pub use reverse_aldous_broder::ReverseAldousBroder;
pub use slot_weights::SlotWeights;
pub use true_prim::TruePrim;
pub use weighted_kruskal::WeightedKruskal;
pub use weights::EdgeWeights;
pub use wilson::Wilson;

use crate::topology::{CellId, PassageGrid, Topology};
use rand::SeedableRng;
use rand::rngs::StdRng;

/// One event of a generic generator, for animation and analysis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum CellStep {
    /// The generator reached `cell` for the first time.
    Visit {
        /// The cell that was reached.
        cell: CellId,
    },
    /// The passage between `from` and `to` was opened.
    Carve {
        /// The cell the passage was opened from.
        from: CellId,
        /// The cell the passage leads to.
        to: CellId,
    },
    /// The generator returned to `to` after a dead end.
    Backtrack {
        /// The cell the generator continues from.
        to: CellId,
    },
    /// `cell` became a candidate for further carving.
    AddToFrontier {
        /// The new frontier cell.
        cell: CellId,
    },
    /// Generation finished. Always the last step.
    Complete,
}

/// Receives the [`CellStep`]s of a generator as they happen.
pub trait CellVisitor {
    /// Called once per step, in order.
    fn on_step(&mut self, step: CellStep);
}

/// Ignores every step.
impl CellVisitor for () {
    fn on_step(&mut self, _step: CellStep) {}
}

/// Records every step.
impl CellVisitor for Vec<CellStep> {
    fn on_step(&mut self, step: CellStep) {
        self.push(step);
    }
}

/// A maze generator that works on any [`Topology`].
///
/// On a connected topology the result is a perfect maze. A topology with several connected
/// components (a split [`Masked`](crate::topology::Masked) grid, for example) gets a spanning
/// forest: one perfect maze per component.
///
/// # Examples
///
/// ```
/// use amaze::generators::{MazeGenerator, Wilson};
/// use amaze::topology::{HexTopology, SquareTopology};
///
/// let generator = Wilson::new(7);
/// assert!(generator.generate(SquareTopology::new(8, 6)).is_perfect());
/// assert!(generator.generate(HexTopology::new(8, 6)).is_perfect());
/// ```
pub trait MazeGenerator {
    /// Opens passages in `grid`, which starts with every passage closed, and reports each
    /// step to `visitor`. Does not emit [`CellStep::Complete`].
    fn carve<T: Topology, V: CellVisitor>(&self, grid: &mut PassageGrid<T>, visitor: &mut V);

    /// Returns the short machine-readable name of the algorithm.
    fn name(&self) -> &'static str;

    /// Returns a one-line human-readable description of the algorithm.
    fn description(&self) -> &'static str;

    /// Generates a maze on `topology`, reporting every step and a final
    /// [`CellStep::Complete`] to `visitor`.
    fn generate_with<T: Topology, V: CellVisitor>(
        &self,
        topology: T,
        visitor: &mut V,
    ) -> PassageGrid<T> {
        let mut grid = PassageGrid::new(topology);
        self.carve(&mut grid, visitor);
        visitor.on_step(CellStep::Complete);

        grid
    }

    /// Generates a maze on `topology`.
    fn generate<T: Topology>(&self, topology: T) -> PassageGrid<T> {
        self.generate_with(topology, &mut ())
    }

    /// Generates a maze on `topology` and returns it with every step taken.
    fn generate_steps<T: Topology>(&self, topology: T) -> (PassageGrid<T>, Vec<CellStep>) {
        let mut steps = Vec::new();
        let grid = self.generate_with(topology, &mut steps);

        (grid, steps)
    }
}

/// Creates the generator's random number generator from its seed.
fn rng_from(seed: u64) -> StdRng {
    StdRng::seed_from_u64(seed)
}

/// Defines the shared constructors of a seeded generator struct with a `seed` field.
macro_rules! seeded_constructors {
    ($name:ident, weighted) => {
        impl $name {
            /// Creates a generator that always produces the same maze for the same seed,
            /// with uniform [`SlotWeights`].
            #[must_use]
            pub const fn new(seed: u64) -> Self {
                Self {
                    seed,
                    weights: SlotWeights::UNIFORM,
                }
            }

            #[cfg(feature = "std")]
            /// Creates a generator with a random seed.
            #[must_use]
            pub fn new_random() -> Self {
                Self::new(rand::random())
            }

            /// Returns the seed.
            #[must_use]
            pub const fn seed(&self) -> u64 {
                self.seed
            }

            /// Sets how strongly each passage direction is preferred.
            #[must_use]
            pub const fn with_slot_weights(mut self, weights: SlotWeights) -> Self {
                self.weights = weights;
                self
            }
        }

        #[cfg(feature = "std")]
        impl Default for $name {
            fn default() -> Self {
                Self::new_random()
            }
        }
    };
    ($name:ident) => {
        impl $name {
            /// Creates a generator that always produces the same maze for the same seed.
            #[must_use]
            pub const fn new(seed: u64) -> Self {
                Self { seed }
            }

            #[cfg(feature = "std")]
            /// Creates a generator with a random seed.
            #[must_use]
            pub fn new_random() -> Self {
                Self::new(rand::random())
            }

            /// Returns the seed.
            #[must_use]
            pub const fn seed(&self) -> u64 {
                self.seed
            }
        }

        #[cfg(feature = "std")]
        impl Default for $name {
            fn default() -> Self {
                Self::new_random()
            }
        }
    };
}

use seeded_constructors;

#[cfg(test)]
mod tests;
