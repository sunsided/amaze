//! Evolutionary level repair: the fewest tile edits that make a map's floor one region.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use crate::automaton::{CellularAutomaton, Rule};
use crate::dungeon::{DungeonGrid, TileType};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use crate::topology::SquareTopology;
use evolutionary_planning::ga::{Config, Ga, Operators};
use evolutionary_planning::operators::selection::Tournament;
use evolutionary_planning::operators::sequence::TwoPoint;
use evolutionary_planning::operators::{initializer_fn, mutation_fn, repair_fn};
use evolutionary_planning::{Limits, SplitMix64, below, chance};

/// A repaired map and how many tiles the repair changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairedLevel {
    /// The map, its floor one 4-connected region, with walls placed around new floor.
    pub grid: DungeonGrid,
    /// Tiles turned from floor to rock or from rock to floor.
    pub edits: usize,
}

/// Repairs disconnected maps with as few tile edits as possible, after Bhaumik et al.,
/// *Evolutionary Level Repair* (2025).
///
/// A genetic algorithm evolves a set of tiles to flip, between floor and rock. The cost
/// is the number of floor regions after the flips minus one, plus the share of tiles
/// flipped, so connecting always wins over saving edits. Unlike tunnelling, flipping can
/// also fill a small pocket when that is cheaper than digging to it. The population
/// starts from both deterministic repairs (tunnel through the fewest walls, and fill all
/// but the largest region); mutations grow, shrink or drop flips, and a final pass undoes
/// every flip the map does not need. The border ring is never touched.
///
/// Needs the `evolve` feature.
///
/// # Examples
///
/// ```
/// use amaze::dungeon::{DungeonGrid, TileType};
/// use amaze::evolve::LevelRepair;
/// use amaze::preamble::GridCoord2D;
///
/// // Two rooms with a two-tile wall between them.
/// let mut broken = DungeonGrid::new(12, 6);
/// for x in (1..5).chain(7..11) {
///     for y in 1..5 {
///         broken.set(GridCoord2D::new(x, y), TileType::Floor);
///     }
/// }
///
/// let repaired = LevelRepair::new(1).with_evaluations(500).repair(&broken);
/// assert_eq!(repaired.edits, 2);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LevelRepair {
    /// Seed of the search.
    seed: u64,
    /// Number of candidate repairs to evaluate.
    evaluations: u64,
}

impl LevelRepair {
    /// Creates a repair with 4,000 evaluations that always gives the same result for the
    /// same seed and map.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            evaluations: 4_000,
        }
    }

    /// Sets the number of candidate repairs to evaluate.
    #[must_use]
    pub const fn with_evaluations(mut self, evaluations: u64) -> Self {
        self.evaluations = evaluations;
        self
    }

    /// Repairs `dungeon`. A map whose floor is already one region, or has none, comes back
    /// unchanged with no edits.
    #[must_use]
    pub fn repair(&self, dungeon: &DungeonGrid) -> RepairedLevel {
        let map = Floor::of(dungeon);
        if map.regions(&vec![false; map.open.len()]) <= 1 {
            return RepairedLevel {
                grid: dungeon.clone(),
                edits: 0,
            };
        }

        let mut flips = self.evolve(&map);
        map.prune(&mut flips);

        RepairedLevel {
            grid: map.apply(dungeon, &flips),
            edits: flips.iter().filter(|&&f| f).count(),
        }
    }

    /// Runs the genetic algorithm from the two deterministic repairs and returns the
    /// cheapest set of flips it found.
    fn evolve(&self, map: &Floor) -> Vec<bool> {
        let seeds = vec![map.tunnelled(), map.largest_only()];
        let fallback = seeds[0].clone();
        let mut ga = Ga::new(
            Config {
                population_size: 24,
                ..Config::default()
            },
            Operators {
                init: initializer_fn(|_| fallback.clone()),
                selection: Tournament { size: 2 },
                crossover: TwoPoint,
                mutation: mutation_fn(|flips: &mut Vec<bool>, rng| map.mutate(flips, rng)),
                repair: repair_fn(|flips: &mut Vec<bool>, _| map.keep_border(flips)),
            },
        );
        let mut cost = |flips: &Vec<bool>| map.cost(flips);
        let outcome = ga.run_from(
            seeds,
            &mut cost,
            &mut Limits::evaluations(self.evaluations),
            &mut (),
            &mut SplitMix64::new(self.seed),
        );

        // No evaluations leave no best genome; the tunnelled seed is then the answer.
        let best = outcome
            .best_genome()
            .cloned()
            .unwrap_or_else(|| fallback.clone());
        if map.regions(&best) == 1 {
            best
        } else {
            fallback
        }
    }
}

/// A map's floor as a flat mask, with the helpers the search needs.
struct Floor {
    /// Tiles per row.
    width: usize,
    /// Rows.
    height: usize,
    /// Whether each tile, row by row, is floor before any flip.
    open: Vec<bool>,
}

impl Floor {
    /// Reads the floor of `dungeon`.
    fn of(dungeon: &DungeonGrid) -> Self {
        let (width, height) = (dungeon.width(), dungeon.height());
        let open = (0..width * height)
            .map(|i| dungeon.is_floor(GridCoord2D::new(i % width, i / width)))
            .collect();

        Self {
            width,
            height,
            open,
        }
    }

    /// Returns a cellular automaton whose dead cells are the floor after `flips`.
    fn automaton(&self, flips: &[bool]) -> CellularAutomaton<SquareTopology> {
        let mut cells = CellularAutomaton::new(
            SquareTopology::new(self.width, self.height),
            Rule::FOUR_FIVE,
        );
        for (cell, (&open, &flip)) in self.open.iter().zip(flips).enumerate() {
            cells.set_alive(cell, open == flip);
        }

        cells
    }

    /// Returns the number of floor regions after `flips`.
    fn regions(&self, flips: &[bool]) -> usize {
        self.automaton(flips).open_region_count()
    }

    /// Returns the cost of `flips`: regions beyond the first, or the tile count when no
    /// floor is left, plus the share of tiles flipped.
    #[expect(clippy::cast_precision_loss, reason = "tile counts are small")]
    fn cost(&self, flips: &[bool]) -> f64 {
        let edits = flips.iter().filter(|&&f| f).count() as f64 / self.open.len() as f64;
        let regions = self.regions(flips);
        let broken = if regions == 0 {
            self.open.len()
        } else {
            regions - 1
        };

        broken as f64 + edits
    }

    /// Returns the flips of tunnelling from the largest region through the fewest walls.
    fn tunnelled(&self) -> Vec<bool> {
        let mut cells = self.automaton(&vec![false; self.open.len()]);
        cells.connect_open_regions();

        (0..self.open.len())
            .map(|c| cells.is_alive(c) == self.open[c])
            .collect()
    }

    /// Returns the flips that fill every region but the largest.
    fn largest_only(&self) -> Vec<bool> {
        let mut cells = self.automaton(&vec![false; self.open.len()]);
        cells.keep_largest_open_region();

        (0..self.open.len())
            .map(|c| cells.is_alive(c) == self.open[c])
            .collect()
    }

    /// Drops a flip, flips a neighbour of a flip, or flips a random tile.
    fn mutate(&self, flips: &mut [bool], rng: &mut dyn rand::Rng) {
        let flipped: Vec<usize> = (0..flips.len()).filter(|&c| flips[c]).collect();
        if flipped.is_empty() || chance(rng, 0.2) {
            flips[below(rng, flips.len())] ^= true;
            return;
        }

        let at = flipped[below(rng, flipped.len())];
        if chance(rng, 0.5) {
            flips[at] = false;
        } else {
            let (x, y) = (at % self.width, at / self.width);
            let next = match below(rng, 4) {
                0 if y > 0 => at - self.width,
                1 if x + 1 < self.width => at + 1,
                2 if y + 1 < self.height => at + self.width,
                3 if x > 0 => at - 1,
                _ => at,
            };
            flips[next] ^= true;
        }

        self.keep_border(flips);
    }

    /// Clears flips on the border ring.
    fn keep_border(&self, flips: &mut [bool]) {
        for (cell, flip) in flips.iter_mut().enumerate() {
            let (x, y) = (cell % self.width, cell / self.width);
            if x == 0 || y == 0 || x + 1 == self.width || y + 1 == self.height {
                *flip = false;
            }
        }
    }

    /// Undoes every flip whose removal keeps the floor one region.
    fn prune(&self, flips: &mut [bool]) {
        for cell in 0..flips.len() {
            if flips[cell] {
                flips[cell] = false;
                if self.regions(flips) != 1 {
                    flips[cell] = true;
                }
            }
        }
    }

    /// Returns `dungeon` with `flips` applied: new floor, filled floor as rock, and walls
    /// around the new floor.
    fn apply(&self, dungeon: &DungeonGrid, flips: &[bool]) -> DungeonGrid {
        let mut grid = dungeon.clone();
        for cell in (0..flips.len()).filter(|&c| flips[c]) {
            let tile = if self.open[cell] {
                TileType::Empty
            } else {
                TileType::Floor
            };
            grid.set(GridCoord2D::new(cell % self.width, cell / self.width), tile);
        }

        grid.place_walls();

        grid
    }
}
