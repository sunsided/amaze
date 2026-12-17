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

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

mod blocks;
mod overlapping;
pub mod samples;
mod tileset;

pub use blocks::{BlockSynthesis, SolvedBlock};
pub use overlapping::{OverlappingModel, SampleError};
pub use tileset::{Tile, Tileset, TilesetError};

use crate::collections::{BinaryHeap, HashMap, VecDeque};
use crate::topology::{CellId, Topology};
use core::cmp::Ordering;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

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

impl core::fmt::Display for WfcError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Unsatisfiable => write!(f, "no tiling satisfies the adjacency rules"),
            Self::BudgetExhausted => write!(f, "the backtrack budget ran out"),
        }
    }
}

impl core::error::Error for WfcError {}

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
/// # Ok::<(), Box<dyn core::error::Error>>(())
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

/// A choice to come back to: where the undo log stood before it, and the cell and tile it
/// chose.
#[derive(Debug, Clone, Copy)]
struct Choice {
    /// Length of the undo log before the choice.
    mark: usize,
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
        let domains: Vec<u64> = self
            .topology
            .cells()
            .map(|cell| self.tileset.fitting(self.topology.slot_count(cell)) & allowed(cell))
            .collect();
        let mut search = Search::new(self.tileset, domains, &mut rng);
        let mut trail: Vec<Choice> = Vec::new();
        let mut backtracks = 0;
        let mut pending: Vec<CellId> = self.topology.cells().collect();
        loop {
            if self.propagate(&mut search, pending.drain(..), &mut visit) {
                let Some(cell) = search.lowest_entropy() else {
                    return Ok(search
                        .domains
                        .iter()
                        .map(|d| d.trailing_zeros() as usize)
                        .collect());
                };

                let tile = self.tileset.pick(search.domains[cell], &mut rng);
                trail.push(Choice {
                    mark: search.log.len(),
                    cell,
                    tile,
                });
                search.set(cell, 1 << tile);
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
            search.undo(choice.mark);
            search.set(
                choice.cell,
                search.domains[choice.cell] & !(1 << choice.tile),
            );
            pending.push(choice.cell);
        }
    }

    /// Removes unsupported tiles from the neighbours of the `changed` cells, and onwards,
    /// until nothing changes; returns `false` when a domain runs empty.
    fn propagate(
        &self,
        search: &mut Search<'_>,
        changed: impl Iterator<Item = CellId>,
        visit: &mut impl FnMut(WfcStep),
    ) -> bool {
        let mut queue: VecDeque<CellId> = changed.collect();
        while let Some(cell) = queue.pop_front() {
            if search.domains[cell] == 0 {
                return false;
            }

            for (slot, neighbour) in self.topology.neighbour_slots(cell) {
                let Some(back) = self.topology.opposite_slot(cell, slot) else {
                    continue;
                };

                let allowed = self.tileset.supported(search.domains[cell], slot, back);
                let narrowed = search.domains[neighbour] & allowed;
                if narrowed != search.domains[neighbour] {
                    search.set(neighbour, narrowed);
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
}

/// The domains of a [`Wfc`] run, with an undo log for backtracking and a heap of the
/// undecided cells by entropy, so that neither a choice nor a pick touches every cell.
struct Search<'a> {
    /// The tiles, for entropies.
    tileset: &'a Tileset,
    /// The tiles each cell may still hold, bit `t` for tile `t`.
    domains: Vec<u64>,
    /// Every domain change as the cell and its domain before, oldest first.
    log: Vec<(CellId, u64)>,
    /// Undecided cells by entropy plus noise; an entry whose domain changed is stale.
    heap: BinaryHeap<Candidate>,
    /// Seeded noise per cell that breaks entropy ties.
    noise: Vec<f64>,
    /// Entropy by domain, since few distinct domains occur.
    entropies: HashMap<u64, f64>,
}

impl<'a> Search<'a> {
    /// Starts from `domains`, with every undecided cell in the heap.
    fn new(tileset: &'a Tileset, domains: Vec<u64>, rng: &mut StdRng) -> Self {
        let noise = domains
            .iter()
            .map(|_| rng.random_range(0.0..1e-6))
            .collect();
        let mut search = Self {
            tileset,
            domains,
            log: Vec::new(),
            heap: BinaryHeap::new(),
            noise,
            entropies: HashMap::new(),
        };
        search.refill();

        search
    }

    /// Rebuilds the heap from the undecided cells.
    fn refill(&mut self) {
        self.heap.clear();
        for cell in 0..self.domains.len() {
            self.push(cell);
        }
    }

    /// Sets the domain of `cell`, logging the old one.
    fn set(&mut self, cell: CellId, domain: u64) {
        self.log.push((cell, self.domains[cell]));
        self.domains[cell] = domain;
        self.enqueue(cell);
    }

    /// Restores every domain changed since the log was `mark` entries long.
    fn undo(&mut self, mark: usize) {
        while self.log.len() > mark {
            let Some((cell, domain)) = self.log.pop() else {
                break;
            };

            self.domains[cell] = domain;
            self.enqueue(cell);
        }
    }

    /// Puts `cell` in the heap with its current domain, if it is undecided.
    fn enqueue(&mut self, cell: CellId) {
        // Stale entries pile up with every change; rebuilding past twice the cells keeps
        // the heap linear in the cells at amortised constant cost per change.
        if self.heap.len() > 2 * self.domains.len() {
            self.refill();
        } else {
            self.push(cell);
        }
    }

    /// Pushes the heap entry of `cell`, if it is undecided.
    fn push(&mut self, cell: CellId) {
        let domain = self.domains[cell];
        if domain.count_ones() > 1 {
            let tileset = self.tileset;
            let entropy = *self
                .entropies
                .entry(domain)
                .or_insert_with(|| tileset.entropy(domain));
            self.heap.push(Candidate {
                entropy: entropy + self.noise[cell],
                cell,
                key: domain,
            });
        }
    }

    /// Returns the undecided cell with the lowest weighted Shannon entropy, ties broken by
    /// seeded noise, or `None` when every cell is decided.
    fn lowest_entropy(&mut self) -> Option<CellId> {
        while let Some(candidate) = self.heap.pop() {
            if self.domains[candidate.cell] == candidate.key {
                return Some(candidate.cell);
            }
        }

        None
    }
}

/// An undecided cell or pattern position in an entropy heap. The heap pops the lowest
/// entropy first, ties by the lower cell; an entry is stale once the cell's `key` (its
/// domain, or its count of patterns left) no longer matches.
#[derive(Debug, Clone, Copy)]
struct Candidate {
    /// Entropy plus tie-breaking noise.
    entropy: f64,
    /// The cell or position.
    cell: usize,
    /// The cell's state when the entry was pushed.
    key: u64,
}

impl Ord for Candidate {
    fn cmp(&self, other: &Self) -> Ordering {
        // Reversed, so that `BinaryHeap`, a max-heap, pops the lowest entropy first.
        other
            .entropy
            .total_cmp(&self.entropy)
            .then_with(|| other.cell.cmp(&self.cell))
    }
}

impl PartialOrd for Candidate {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Candidate {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Candidate {}
