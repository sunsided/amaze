//! Simple tiled Wave Function Collapse with backtracking, on any [`Topology`].
//!
//! ```mermaid
//! flowchart LR
//!     P[Propagate] -->|contradiction| B[Backtrack: ban the last choice]
//!     B --> P
//!     P -->|stable| C{All cells decided?}
//!     C -->|no| O[Observe: collapse the lowest-entropy cell]
//!     O --> P
//!     C -->|yes| D[Done]
//! ```

#[cfg(test)]
mod tests;

mod blocks;
mod overlapping;
pub mod samples;
mod tileset;

pub use blocks::{BlockSynthesis, SolvedBlock};
pub use overlapping::{OverlappingModel, SampleError};
pub use tileset::{Tile, Tileset, TilesetError};

use crate::topology::{CellId, Topology};
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use std::collections::{HashMap, VecDeque};

/// One event of a [`Wfc`] run, for animation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WfcStep {
    /// `cell` was collapsed to `tile` by choice.
    Collapse {
        /// The collapsed cell.
        cell: CellId,
        /// The chosen tile.
        tile: usize,
    },
    /// Propagation left `cell` with a single possible tile.
    Settle {
        /// The settled cell.
        cell: CellId,
        /// Its only tile.
        tile: usize,
    },
    /// The choice at `cell` led to a contradiction and was undone.
    Backtrack {
        /// The cell whose choice was undone.
        cell: CellId,
    },
}

/// Why a [`Wfc`] run found no tiling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WfcError {
    /// No tiling exists: backtracking undid every choice.
    Unsatisfiable,
    /// The backtrack budget ran out first.
    BudgetExhausted,
}

impl std::fmt::Display for WfcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unsatisfiable => write!(f, "no tiling satisfies the adjacency rules"),
            Self::BudgetExhausted => write!(f, "the backtrack budget ran out"),
        }
    }
}

impl std::error::Error for WfcError {}

/// Tiled Wave Function Collapse (Gumin; as constraint solving: Karth and Smith 2017) over
/// any [`Topology`]. Every cell starts with every tile whose sockets fit its slot count;
/// two neighbours fit when the touching sockets are equal. Each round collapses the
/// undecided cell of lowest weighted entropy (seeded noise breaks ties) to a tile drawn by
/// weight, then propagates arc consistency (AC-3). A contradiction undoes the latest choice
/// and bans that tile there, up to a backtrack budget.
///
/// # Examples
///
/// ```
/// use amaze::topology::{SquareTopology, Topology};
/// use amaze::wfc::{Tile, Tileset, Wfc};
///
/// // Land, coast and sea: sockets are 0 (land) and 1 (sea), north/east/south/west.
/// let tileset = Tileset::new(vec![
///     Tile::new(3.0, vec![0, 0, 0, 0]),
///     Tile::new(1.0, vec![0, 1, 0, 0]),
///     Tile::new(3.0, vec![1, 1, 1, 1]),
///     Tile::new(1.0, vec![0, 0, 0, 1]),
/// ])?;
/// let grid = SquareTopology::new(12, 8);
/// let tiles = Wfc::new(&grid, &tileset, 7).solve()?;
/// assert_eq!(tiles.len(), grid.cell_count());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Wfc<'a, T> {
    /// The cells and their adjacency.
    topology: &'a T,
    /// The tiles and their sockets.
    tileset: &'a Tileset,
    /// Seed of the random number generator.
    seed: u64,
    /// Number of backtracks before giving up.
    budget: usize,
}

/// A choice to come back to: the domains before it, and the cell and tile it chose.
#[derive(Debug, Clone)]
struct Choice {
    /// Every cell's domain before the choice.
    domains: Vec<u64>,
    /// The collapsed cell.
    cell: CellId,
    /// The tile it was collapsed to.
    tile: usize,
}

impl<'a, T: Topology> Wfc<'a, T> {
    /// Creates a run over `topology` with `tileset` and a backtrack budget of 1,000.
    #[must_use]
    pub const fn new(topology: &'a T, tileset: &'a Tileset, seed: u64) -> Self {
        Self {
            topology,
            tileset,
            seed,
            budget: 1000,
        }
    }

    /// Sets the number of backtracks before giving up.
    #[must_use]
    pub const fn with_budget(mut self, budget: usize) -> Self {
        self.budget = budget;
        self
    }

    /// Returns the tile of every cell.
    ///
    /// # Errors
    ///
    /// [`WfcError::Unsatisfiable`] when no tiling exists, [`WfcError::BudgetExhausted`]
    /// when the backtrack budget runs out first.
    pub fn solve(&self) -> Result<Vec<usize>, WfcError> {
        self.solve_with(|_| {})
    }

    /// Returns the tile of every cell and reports every collapse, settled cell and
    /// backtrack to `visit`.
    ///
    /// # Errors
    ///
    /// As [`Self::solve`].
    pub fn solve_with(&self, visit: impl FnMut(WfcStep)) -> Result<Vec<usize>, WfcError> {
        self.run(|_| u64::MAX, visit)
    }

    /// Returns the tile of every cell, each cell limited to the tiles set in its entry of
    /// `allowed` (bit `t` for tile `t`); for pre-placed tiles or fixed borders.
    ///
    /// # Errors
    ///
    /// As [`Self::solve`].
    ///
    /// # Panics
    ///
    /// Panics when `allowed` is shorter than the topology's cell count.
    pub fn solve_within(&self, allowed: &[u64]) -> Result<Vec<usize>, WfcError> {
        self.run(|cell| allowed[cell], |_| {})
    }

    /// Runs the solver from the fitting tiles of each cell limited by `allowed`.
    fn run(
        &self,
        allowed: impl Fn(CellId) -> u64,
        mut visit: impl FnMut(WfcStep),
    ) -> Result<Vec<usize>, WfcError> {
        let mut rng = StdRng::seed_from_u64(self.seed);
        let mut entropies = HashMap::new();
        let mut domains: Vec<u64> = self
            .topology
            .cells()
            .map(|cell| self.tileset.fitting(self.topology.slot_count(cell)) & allowed(cell))
            .collect();
        let mut trail: Vec<Choice> = Vec::new();
        let mut backtracks = 0;
        let mut pending: Vec<CellId> = self.topology.cells().collect();
        loop {
            if self.propagate(&mut domains, pending.drain(..), &mut visit) {
                let Some(cell) = self.lowest_entropy(&domains, &mut entropies, &mut rng) else {
                    return Ok(domains
                        .iter()
                        .map(|d| d.trailing_zeros() as usize)
                        .collect());
                };

                let tile = self.tileset.pick(domains[cell], &mut rng);
                trail.push(Choice {
                    domains: domains.clone(),
                    cell,
                    tile,
                });
                domains[cell] = 1 << tile;
                visit(WfcStep::Collapse { cell, tile });
                pending.push(cell);
                continue;
            }

            // Contradiction: undo the latest choice and ban its tile there.
            let Some(choice) = trail.pop() else {
                return Err(WfcError::Unsatisfiable);
            };

            backtracks += 1;
            if backtracks > self.budget {
                return Err(WfcError::BudgetExhausted);
            }

            visit(WfcStep::Backtrack { cell: choice.cell });
            domains = choice.domains;
            domains[choice.cell] &= !(1 << choice.tile);
            pending.push(choice.cell);
        }
    }

    /// Removes unsupported tiles from the neighbours of the `changed` cells, and onwards,
    /// until nothing changes; returns `false` when a domain runs empty.
    fn propagate(
        &self,
        domains: &mut [u64],
        changed: impl Iterator<Item = CellId>,
        visit: &mut impl FnMut(WfcStep),
    ) -> bool {
        let mut queue: VecDeque<CellId> = changed.collect();
        while let Some(cell) = queue.pop_front() {
            if domains[cell] == 0 {
                return false;
            }

            for (slot, neighbour) in self.topology.neighbour_slots(cell) {
                let Some(back) = self.topology.opposite_slot(cell, slot) else {
                    continue;
                };

                let allowed = self.tileset.supported(domains[cell], slot, back);
                let narrowed = domains[neighbour] & allowed;
                if narrowed != domains[neighbour] {
                    domains[neighbour] = narrowed;
                    if narrowed == 0 {
                        return false;
                    }

                    if narrowed.is_power_of_two() {
                        visit(WfcStep::Settle {
                            cell: neighbour,
                            tile: narrowed.trailing_zeros() as usize,
                        });
                    }

                    queue.push_back(neighbour);
                }
            }
        }

        true
    }

    /// Returns the undecided cell with the lowest weighted Shannon entropy, ties broken by
    /// seeded noise, or `None` when every cell is decided. Entropies are cached by domain,
    /// since few distinct domains occur.
    fn lowest_entropy(
        &self,
        domains: &[u64],
        entropies: &mut HashMap<u64, f64>,
        rng: &mut StdRng,
    ) -> Option<CellId> {
        domains
            .iter()
            .enumerate()
            .filter(|(_, domain)| domain.count_ones() > 1)
            .map(|(cell, &domain)| {
                let entropy = *entropies
                    .entry(domain)
                    .or_insert_with(|| self.tileset.entropy(domain));
                (entropy + rng.random_range(0.0..1e-6), cell)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, cell)| cell)
    }
}
