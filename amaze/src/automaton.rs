//! Life-like cellular automata on any topology, for mazes and caves.
//!
//! Cells are alive (walls) or dead (open floor). Each generation, a cell is born or
//! survives depending on how many of its neighbours are alive, as a [`Rule`] in B/S
//! notation says: `B3/S12345` grows mazes, `B3/S1234` ("Mazectric") straighter ones.
//! Neighbours are the topology's: a [`Square8Topology`](crate::topology::Square8Topology)
//! counts the Moore neighbourhood, a [`HexTopology`](crate::topology::HexTopology) six
//! cells.
//!
//! The result is usually disconnected; [`CellularAutomaton::connect_open_regions`] carves
//! the fewest walls that join every open region.
//!
//! ```mermaid
//! flowchart LR
//!     R[random fill] --> S[step until stable]
//!     S --> C[connect_open_regions]
//! ```
//!
//! # Examples
//!
//! ```
//! use amaze::automaton::{CellularAutomaton, Rule};
//! use amaze::topology::Square8Topology;
//!
//! let mut maze = CellularAutomaton::random(Square8Topology::new(24, 24), Rule::MAZE, 7, 0.3);
//! maze.run(200);
//! maze.connect_open_regions();
//! assert_eq!(maze.open_region_count(), 1);
//! ```

use crate::prelude_alloc::*;
mod regions;
mod rule;
#[cfg(test)]
mod tests;

pub use rule::{Rule, RuleError};

use crate::topology::{CellId, Topology};
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

/// A life-like cellular automaton on the cells of a topology.
#[derive(Debug, Clone)]
pub struct CellularAutomaton<T> {
    /// The cells and their neighbours.
    topology: T,
    /// The birth and survival rule.
    rule: Rule,
    /// Whether each cell is alive (a wall).
    alive: Vec<bool>,
    /// Cells that changed in the last generation or carve, for incremental rendering.
    changed: Vec<CellId>,
}

impl<T: Topology> CellularAutomaton<T> {
    /// Creates an automaton with every cell dead.
    #[must_use]
    pub fn new(topology: T, rule: Rule) -> Self {
        let alive = vec![false; topology.cell_count()];

        Self {
            topology,
            rule,
            alive,
            changed: Vec::new(),
        }
    }

    /// Creates an automaton whose cells are alive with probability `density` (`0..=1`); the
    /// same seed gives the same start.
    #[must_use]
    pub fn random(topology: T, rule: Rule, seed: u64, density: f64) -> Self {
        let mut rng = StdRng::seed_from_u64(seed);
        let density = density.clamp(0.0, 1.0);
        let mut automaton = Self::new(topology, rule);
        for alive in &mut automaton.alive {
            *alive = rng.random_bool(density);
        }

        automaton
    }

    /// Returns the topology.
    #[must_use]
    pub const fn topology(&self) -> &T {
        &self.topology
    }

    /// Returns the rule.
    #[must_use]
    pub const fn rule(&self) -> Rule {
        self.rule
    }

    /// Returns whether each cell is alive (a wall), indexed by cell id.
    #[must_use]
    pub fn alive(&self) -> &[bool] {
        &self.alive
    }

    /// Returns whether `cell` is alive (a wall).
    #[must_use]
    pub fn is_alive(&self, cell: CellId) -> bool {
        self.alive[cell]
    }

    /// Sets whether `cell` is alive.
    pub fn set_alive(&mut self, cell: CellId, alive: bool) {
        self.alive[cell] = alive;
    }

    /// Returns the cells that changed in the last [`step`](Self::step) or
    /// [`connect_open_regions`](Self::connect_open_regions).
    #[must_use]
    pub fn changed(&self) -> &[CellId] {
        &self.changed
    }

    /// Advances one generation and returns the cells that changed; none once stable.
    pub fn step(&mut self) -> &[CellId] {
        self.changed.clear();
        for cell in self.topology.cells() {
            let neighbours = self
                .topology
                .neighbours(cell)
                .filter(|&n| self.alive[n])
                .count();
            if self.rule.next(self.alive[cell], neighbours) != self.alive[cell] {
                self.changed.push(cell);
            }
        }

        for &cell in &self.changed {
            self.alive[cell] = !self.alive[cell];
        }

        &self.changed
    }

    /// Steps until a generation changes nothing, at most `max_generations` times, and returns
    /// how many generations ran.
    pub fn run(&mut self, max_generations: usize) -> usize {
        for generation in 0..max_generations {
            if self.step().is_empty() {
                return generation;
            }
        }

        max_generations
    }
}
