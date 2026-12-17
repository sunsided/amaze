//! Elite Lanes: quality-diversity road networks on a lattice of junctions.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use crate::city::{CityGrid, CityTile, RoadClass};
use crate::collections::VecDeque;
use crate::grid_coord_2d::GridCoord2D;
use evolutionary_planning::map_elites::{Config, Grid, MapElites};
use evolutionary_planning::operators::discrete::{BitFlip, RandomBits};
use evolutionary_planning::operators::sequence::UniformCrossover;
use evolutionary_planning::operators::{NoRepair, Variation};
use evolutionary_planning::{Limits, SplitMix64, below};

/// Cost added per destination the network cannot reach from the first one.
const UNREACHED: f64 = 10.0;

/// A road network the search kept.
#[derive(Debug, Clone, PartialEq)]
pub struct RoadElite {
    /// The roads as streets, with plazas at the destinations.
    pub city: CityGrid,
    /// Roads built among all lattice roads, in `0..=1`.
    pub length: f64,
    /// Roads that are not bridges among the roads built, in `0..=1`: 0 for a tree, 1 when
    /// every road can close without cutting anyone off.
    pub redundancy: f64,
    /// Mean ratio of road distance to straight grid distance between destination pairs,
    /// at least 1, or more than 10 when some are cut off.
    pub detour: f64,
}

impl RoadElite {
    /// Returns whether the network joins every destination.
    #[must_use]
    pub fn joins_all(&self) -> bool {
        self.detour < UNREACHED
    }
}

/// Evolves road networks with MAP-Elites, after Morys-Magiera et al., *Elite Lanes:
/// Evolutionary Generation of Realistic Small-Scale Road Networks* (2026).
///
/// Junctions sit on a lattice `spacing` tiles apart, and a genome says which lattice
/// roads are built. Roads that only lead to dead ends away from a destination are pruned
/// before scoring. The archive spreads networks along length and redundancy, and keeps
/// per cell the one with the shortest detours between random destinations; a network
/// that leaves a destination unreached costs 10 per destination.
///
/// Needs the `evolve` feature.
///
/// # Examples
///
/// ```
/// use amaze::evolve::RoadExplorer;
///
/// let elites = RoadExplorer::new().with_evaluations(400).run(48, 32, 1);
/// assert!(elites.iter().any(|e| e.detour < 2.0 && e.redundancy > 0.5));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoadExplorer {
    /// Tiles between neighbouring junctions, at least 2.
    spacing: usize,
    /// Number of destinations to join, at least 2.
    destinations: usize,
    /// Archive cells along each measure.
    bins: usize,
    /// Number of networks to score.
    evaluations: u64,
}

/// The junction lattice of one run and its destinations.
struct Lattice {
    /// Junctions per row.
    cols: usize,
    /// Junction rows.
    rows: usize,
    /// For each lattice road, its two junctions; east roads first, then south roads.
    roads: Vec<(usize, usize)>,
    /// The destination junctions, all different.
    destinations: Vec<usize>,
}

impl RoadExplorer {
    /// Creates an explorer with junctions 6 tiles apart, 6 destinations, 8 × 8 archive
    /// cells and 2,000 evaluations.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            spacing: 6,
            destinations: 6,
            bins: 8,
            evaluations: 2_000,
        }
    }

    /// Sets the tiles between neighbouring junctions; at least 2.
    #[must_use]
    pub fn with_spacing(mut self, spacing: usize) -> Self {
        self.spacing = spacing.max(2);
        self
    }

    /// Sets the number of destinations; at least 2, and at most the junction count.
    #[must_use]
    pub fn with_destinations(mut self, destinations: usize) -> Self {
        self.destinations = destinations.max(2);
        self
    }

    /// Sets the archive cells along each measure; at least 1.
    #[must_use]
    pub fn with_bins(mut self, bins: usize) -> Self {
        self.bins = bins.max(1);
        self
    }

    /// Sets the number of networks to score.
    #[must_use]
    pub const fn with_evaluations(mut self, evaluations: u64) -> Self {
        self.evaluations = evaluations;
        self
    }

    /// Runs the search for a `width × height` map, seeded with `seed`, and returns the
    /// archive's networks. Maps too small for two junctions on a side give none.
    #[must_use]
    pub fn run(&self, width: usize, height: usize, seed: u64) -> Vec<RoadElite> {
        let Some(lattice) = self.lattice(width, height, seed) else {
            return Vec::new();
        };

        let mut search = MapElites::new(
            Config::default(),
            Variation {
                init: RandomBits {
                    len: lattice.roads.len(),
                },
                crossover: UniformCrossover { swap: 0.5 },
                mutation: BitFlip::default(),
                repair: NoRepair,
            },
        );
        let mut problem = |built: &Vec<bool>, descriptor: &mut [f64]| {
            let score = lattice.score(&lattice.prune(built));
            descriptor.copy_from_slice(&[score.0, score.1]);
            score.2
        };
        let grid = Grid::new(vec![0.0; 2], vec![1.0; 2], vec![self.bins; 2]);
        let outcome = search.run(
            &mut problem,
            grid,
            &mut Limits::evaluations(self.evaluations),
            &mut (),
            &mut SplitMix64::new(seed),
        );

        outcome
            .archive
            .elites()
            .map(|(_, elite)| {
                let built = lattice.prune(&elite.genome);
                let (length, redundancy, detour) = lattice.score(&built);

                RoadElite {
                    city: lattice.draw(&built, self.spacing, width, height),
                    length,
                    redundancy,
                    detour,
                }
            })
            .collect()
    }

    /// Lays out the junction lattice for a `width × height` map and draws destinations
    /// with `seed`; `None` when fewer than two junctions fit on a side.
    fn lattice(&self, width: usize, height: usize, seed: u64) -> Option<Lattice> {
        let (cols, rows) = (
            width.saturating_sub(1) / self.spacing + 1,
            height.saturating_sub(1) / self.spacing + 1,
        );
        if cols < 2 || rows < 2 || width == 0 || height == 0 {
            return None;
        }

        let east =
            (0..rows).flat_map(|y| (0..cols - 1).map(move |x| (y * cols + x, y * cols + x + 1)));
        let south =
            (0..rows - 1).flat_map(|y| (0..cols).map(move |x| (y * cols + x, (y + 1) * cols + x)));
        let mut junctions: Vec<usize> = (0..cols * rows).collect();
        let mut rng = SplitMix64::new(seed ^ 0xD1B5_4A32_D192_ED03);
        for i in (1..junctions.len()).rev() {
            junctions.swap(i, below(&mut rng, i + 1));
        }
        junctions.truncate(self.destinations.min(cols * rows));

        Some(Lattice {
            cols,
            rows,
            roads: east.chain(south).collect(),
            destinations: junctions,
        })
    }
}

impl Default for RoadExplorer {
    fn default() -> Self {
        Self::new()
    }
}

impl Lattice {
    /// Returns `built` without roads that lead only to dead ends away from destinations.
    fn prune(&self, built: &[bool]) -> Vec<bool> {
        let mut built = built.to_vec();
        loop {
            let degree = self.degrees(&built);
            let dangling: Vec<usize> = (0..self.roads.len())
                .filter(|&r| built[r])
                .filter(|&r| {
                    let (a, b) = self.roads[r];
                    (degree[a] == 1 && !self.destinations.contains(&a))
                        || (degree[b] == 1 && !self.destinations.contains(&b))
                })
                .collect();
            if dangling.is_empty() {
                return built;
            }

            for road in dangling {
                built[road] = false;
            }
        }
    }

    /// Returns how many built roads meet at each junction.
    fn degrees(&self, built: &[bool]) -> Vec<usize> {
        let mut degree = vec![0; self.cols * self.rows];
        for (&(a, b), _) in self.roads.iter().zip(built).filter(|&(_, &on)| on) {
            degree[a] += 1;
            degree[b] += 1;
        }

        degree
    }

    /// Returns the length share, the redundancy and the detour of a network.
    #[expect(clippy::cast_precision_loss, reason = "lattices are small")]
    fn score(&self, built: &[bool]) -> (f64, f64, f64) {
        let on: Vec<usize> = (0..self.roads.len()).filter(|&r| built[r]).collect();
        let length = on.len() as f64 / self.roads.len() as f64;
        let bridges = on.iter().filter(|&&r| self.is_bridge(built, r)).count();
        let redundancy = if on.is_empty() {
            0.0
        } else {
            1.0 - bridges as f64 / on.len() as f64
        };

        (length, redundancy, self.detour(built))
    }

    /// Returns whether closing built road `road` cuts its two junctions apart.
    fn is_bridge(&self, built: &[bool], road: usize) -> bool {
        let mut without = built.to_vec();
        without[road] = false;
        let (a, b) = self.roads[road];

        self.distances(&without, a)[b] == usize::MAX
    }

    /// Returns the road distance in lattice steps from `from` to every junction.
    fn distances(&self, built: &[bool], from: usize) -> Vec<usize> {
        let mut steps = vec![usize::MAX; self.cols * self.rows];
        steps[from] = 0;
        let mut queue = VecDeque::from([from]);
        while let Some(at) = queue.pop_front() {
            for (&(a, b), _) in self.roads.iter().zip(built).filter(|&(_, &on)| on) {
                let next = if a == at {
                    b
                } else if b == at {
                    a
                } else {
                    continue;
                };
                if steps[next] == usize::MAX {
                    steps[next] = steps[at] + 1;
                    queue.push_back(next);
                }
            }
        }

        steps
    }

    /// Returns the mean ratio of road to grid distance over destination pairs, plus
    /// [`UNREACHED`] per destination the first one cannot reach.
    #[expect(clippy::cast_precision_loss, reason = "lattices are small")]
    fn detour(&self, built: &[bool]) -> f64 {
        let (mut ratios, mut pairs, mut unreached) = (0.0, 0_usize, 0_usize);
        for (i, &from) in self.destinations.iter().enumerate() {
            let steps = self.distances(built, from);
            for &to in &self.destinations[i + 1..] {
                if steps[to] == usize::MAX {
                    unreached += usize::from(i == 0);
                    continue;
                }

                let grid = (from % self.cols).abs_diff(to % self.cols)
                    + (from / self.cols).abs_diff(to / self.cols);
                ratios += steps[to] as f64 / grid as f64;
                pairs += 1;
            }
        }

        let mean = if pairs == 0 {
            1.0
        } else {
            ratios / pairs as f64
        };

        mean + UNREACHED * unreached as f64
    }

    /// Rasterises a network: each built road as a street, destinations as plazas.
    fn draw(&self, built: &[bool], spacing: usize, width: usize, height: usize) -> CityGrid {
        let mut city = CityGrid::new(width, height);
        let at = |junction: usize| {
            (
                (junction % self.cols) * spacing,
                (junction / self.cols) * spacing,
            )
        };
        for (&(a, b), _) in self.roads.iter().zip(built).filter(|&(_, &on)| on) {
            let ((ax, ay), (bx, by)) = (at(a), at(b));
            for y in ay..=by.min(height - 1) {
                for x in ax..=bx.min(width - 1) {
                    city.set(GridCoord2D::new(x, y), CityTile::Road(RoadClass::Street));
                }
            }
        }

        for &junction in &self.destinations {
            let (x, y) = at(junction);
            city.set(GridCoord2D::new(x, y), CityTile::Plaza);
        }

        city
    }
}
