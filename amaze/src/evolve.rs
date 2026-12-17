//! Quality diversity over generator settings: MAP-Elites from
//! [`evolutionary-planning`](https://sunsided.github.io/planning-and-search/crates/evolutionary-planning/)
//! searches a registered generator's parameters and seed for maps that differ along two
//! measures, keeping the best-connected map for every combination.

use crate::prelude_alloc::*;
mod missions;
mod repair;
mod roads;
#[cfg(test)]
mod tests;
mod wfc;

pub use missions::{MissionElite, MissionExplorer, MissionMeasure};
pub use repair::{LevelRepair, RepairedLevel};
pub use roads::{RoadElite, RoadExplorer};
pub use wfc::{EvolvedSample, SampleEvolver};

use crate::collections::VecDeque;
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use crate::registry::{Generator, Map, ParamKind, Settings, Value};
use crate::topology::Topology;
use evolutionary_planning::map_elites::{Config, Grid, MapElites};
use evolutionary_planning::operators::real::{Bounds, Clamp, Gaussian};
use evolutionary_planning::operators::{NoCrossover, Variation};
use evolutionary_planning::{Limits, SplitMix64};

/// A property of a map, as a share between 0 and 1, that the archive spreads its maps
/// along.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Measure {
    /// Open tiles among all tiles: how much of the map can be walked.
    Open,
    /// Open tiles with exactly one open neighbour, among the open tiles: how many dead
    /// ends the map has.
    DeadEnds,
    /// Open tiles with three or four open neighbours, among the open tiles: how often
    /// ways branch.
    Junctions,
    /// How hard the map is for multi-agent pathfinding: 16 agents cross the largest open
    /// region with PIBT, and the value is `1 - 1 / delay` for their
    /// [`Crowd::delay`](crate::crowds::Crowd::delay), so 0 when nobody waits; 1 when
    /// the region is too small or the planner gives up. Needs the `crowds` feature.
    #[cfg(feature = "crowds")]
    Delay,
}

/// A map the search kept: the settings that build it, where it lies along the two
/// measures, and how much of its open ground lies outside its largest region.
#[derive(Debug, Clone, PartialEq)]
pub struct Elite {
    /// Settings that rebuild the map with [`Generator::generate`].
    pub settings: Settings,
    /// The map's value of each measure, in the order given to [`Explorer::new`].
    pub measures: [f64; 2],
    /// Share of the open tiles outside the largest 4-connected region; 0 for a
    /// connected map. The search minimises it.
    pub disconnected: f64,
}

/// Explores a registered generator with MAP-Elites (Mouret and Clune 2015).
///
/// Each genome holds one gene per parameter plus one for the seed, all in `0..=1`; a
/// Gaussian mutation varies them. Every candidate map lands in the cell of a `bins` ×
/// `bins` grid over the two measures, and each cell keeps the candidate whose open
/// ground is best connected. The result spans the generator's expressive range: one
/// good map for every reachable combination of the measures.
///
/// Needs the `evolve` feature.
///
/// # Examples
///
/// ```
/// use amaze::evolve::{Explorer, Measure};
/// use amaze::registry;
///
/// let caves = registry::find("caves").expect("registered");
/// let elites = Explorer::new(caves, [Measure::Open, Measure::DeadEnds])
///     .with_size(32, 24)
///     .with_evaluations(150)
///     .run(1);
/// assert!(elites.len() > 3);
/// assert_eq!(elites[0].settings, caves.parse_query(&caves.to_query(&elites[0].settings))?);
/// # Ok::<(), amaze::registry::QueryError>(())
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Explorer {
    /// The generator whose settings are searched.
    generator: &'static Generator,
    /// The two measures spanning the archive.
    measures: [Measure; 2],
    /// Map width and height in the generator's units; its default size unless set.
    size: (usize, usize),
    /// Cells of the archive along each measure.
    bins: usize,
    /// Number of maps to generate and measure.
    evaluations: u64,
}

impl Explorer {
    /// Creates an explorer of `generator` along `measures`, at the generator's default
    /// size, with 8 × 8 cells and 500 evaluations.
    #[must_use]
    pub const fn new(generator: &'static Generator, measures: [Measure; 2]) -> Self {
        Self {
            generator,
            measures,
            size: generator.default_size,
            bins: 8,
            evaluations: 500,
        }
    }

    /// Sets the map size in the generator's units.
    #[must_use]
    pub const fn with_size(mut self, width: usize, height: usize) -> Self {
        self.size = (width, height);
        self
    }

    /// Sets the number of archive cells along each measure; at least 1.
    #[must_use]
    pub fn with_bins(mut self, bins: usize) -> Self {
        self.bins = bins.max(1);
        self
    }

    /// Sets the number of maps to generate and measure.
    #[must_use]
    pub const fn with_evaluations(mut self, evaluations: u64) -> Self {
        self.evaluations = evaluations;
        self
    }

    /// Runs the search, seeded with `seed`, and returns the archive's maps, ordered by
    /// archive cell: along the first measure, then the second.
    #[must_use]
    pub fn run(&self, seed: u64) -> Vec<Elite> {
        let genes = self.generator.params.len() + 1;
        let bounds = Bounds::uniform(genes, 0.0, 1.0);
        let mut search = MapElites::new(
            Config::default(),
            Variation {
                init: bounds.clone(),
                crossover: NoCrossover,
                mutation: Gaussian {
                    sigma: 0.15,
                    rate: None,
                },
                repair: Clamp(bounds),
            },
        );
        let mut problem = |genome: &Vec<f64>, descriptor: &mut [f64]| {
            let (measures, disconnected) = self.evaluate(&self.decode(genome));
            descriptor.copy_from_slice(&measures);
            disconnected
        };
        let grid = Grid::new(vec![0.0; 2], vec![1.0; 2], vec![self.bins; 2]);
        let mut budget = Limits::evaluations(self.evaluations);
        let outcome = search.run(
            &mut problem,
            grid,
            &mut budget,
            &mut (),
            &mut SplitMix64::new(seed),
        );

        outcome
            .archive
            .elites()
            .map(|(_, elite)| Elite {
                settings: self.decode(&elite.genome),
                measures: [elite.descriptor[0], elite.descriptor[1]],
                disconnected: elite.cost,
            })
            .collect()
    }

    /// Turns a genome into settings: one gene per parameter, scaled into its range, and
    /// the last gene as the seed.
    fn decode(&self, genome: &[f64]) -> Settings {
        let mut settings = self.generator.default_settings();
        (settings.width, settings.height) = self.size;
        settings.values = self
            .generator
            .params
            .iter()
            .zip(genome)
            .map(|(param, &gene)| param.clamp(gene_value(param.kind, gene)))
            .collect();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a gene in 0..=1 scaled to u32"
        )]
        let seed = (genome.last().copied().unwrap_or(0.0) * f64::from(u32::MAX)) as u64;
        settings.seed = seed;

        settings
    }

    /// Generates the map for `settings`, and returns its two measures and the share of
    /// open tiles outside its largest region.
    fn evaluate(&self, settings: &Settings) -> ([f64; 2], f64) {
        let open = OpenTiles::of(&self.generator.generate(settings));

        (self.measures.map(|m| open.measure(m)), open.disconnected())
    }
}

/// Returns the parameter value that `gene`, in `0..=1`, stands for.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "small parameter ranges"
)]
fn gene_value(kind: ParamKind, gene: f64) -> Value {
    match kind {
        ParamKind::Int { min, max } => Value::Int(min + (gene * (max - min) as f64).round() as i64),
        ParamKind::Float { min, max } => Value::Float(gene.mul_add(max - min, min)),
        ParamKind::Bool => Value::Bool(gene >= 0.5),
        ParamKind::Choice(options) => Value::Choice(
            ((gene * options.len() as f64) as usize).min(options.len().saturating_sub(1)),
        ),
    }
}

/// Which tiles of a map can be walked, row by row. A maze of `w × h` cells becomes
/// `(2w + 1) × (2h + 1)` tiles: cells at odd coordinates, passages between them.
struct OpenTiles {
    /// Width in tiles.
    width: usize,
    /// Height in tiles.
    height: usize,
    /// Whether each tile can be walked, row by row.
    open: Vec<bool>,
}

impl OpenTiles {
    /// Returns the walkable tiles of `map`: maze cells and passages, dungeon floor, or
    /// walkable city tiles.
    fn of(map: &Map) -> Self {
        match map {
            Map::Maze(maze) => {
                let grid = maze.topology();
                let (width, height) = (2 * grid.width() + 1, 2 * grid.height() + 1);
                let mut open = vec![false; width * height];
                for cell in grid.cells() {
                    let c = grid.coord(cell);
                    open[(2 * c.y + 1) * width + 2 * c.x + 1] = true;
                    for next in maze.open_neighbours(cell) {
                        let n = grid.coord(next);
                        open[(c.y + n.y + 1) * width + c.x + n.x + 1] = true;
                    }
                }

                Self {
                    width,
                    height,
                    open,
                }
            }
            Map::Dungeon(dungeon) => {
                Self::from_fn(dungeon.width(), dungeon.height(), |c| dungeon.is_floor(c))
            }
            Map::City(city) => Self::from_fn(city.width(), city.height(), |c| {
                city.get(c).is_some_and(crate::city::CityTile::is_walkable)
            }),
        }
    }

    /// Builds the tiles of a `width × height` map from a test per coordinate.
    fn from_fn(width: usize, height: usize, open: impl Fn(GridCoord2D) -> bool) -> Self {
        let open = (0..width * height)
            .map(|i| open(GridCoord2D::new(i % width, i / width)))
            .collect();

        Self {
            width,
            height,
            open,
        }
    }

    /// Returns the open 4-neighbours of tile `index`.
    fn open_neighbours(&self, index: usize) -> impl Iterator<Item = usize> + '_ {
        let (x, y) = (index % self.width, index / self.width);
        [
            (y > 0).then(|| index - self.width),
            (x + 1 < self.width).then_some(index + 1),
            (y + 1 < self.height).then(|| index + self.width),
            (x > 0).then(|| index - 1),
        ]
        .into_iter()
        .flatten()
        .filter(|&n| self.open[n])
    }

    /// Returns the value of `measure`, between 0 and 1; 0 for a map without open tiles.
    #[expect(clippy::cast_precision_loss, reason = "tile counts are small")]
    fn measure(&self, measure: Measure) -> f64 {
        let open: Vec<usize> = (0..self.open.len()).filter(|&i| self.open[i]).collect();
        let share = |count: usize, of: usize| {
            if of == 0 {
                0.0
            } else {
                count as f64 / of as f64
            }
        };
        let with_degree = |test: fn(usize) -> bool| {
            open.iter()
                .filter(|&&i| test(self.open_neighbours(i).count()))
                .count()
        };

        match measure {
            Measure::Open => share(open.len(), self.open.len()),
            Measure::DeadEnds => share(with_degree(|d| d == 1), open.len()),
            Measure::Junctions => share(with_degree(|d| d >= 3), open.len()),
            #[cfg(feature = "crowds")]
            Measure::Delay => self.delay(),
        }
    }

    /// Returns `1 - 1 / delay` of 16 PIBT agents crossing the map, or 1 when they cannot.
    #[cfg(feature = "crowds")]
    fn delay(&self) -> f64 {
        use crate::crowds::{Crowd, Planner};

        let open = |c: GridCoord2D| self.open[c.y * self.width + c.x];
        Crowd::plan(self.width, self.height, open, 16, 0, Planner::Pibt)
            .map_or(1.0, |crowd| 1.0 - 1.0 / crowd.delay().max(1.0))
    }

    /// Returns the share of open tiles outside the largest 4-connected region; 1 for a
    /// map without open tiles.
    #[expect(clippy::cast_precision_loss, reason = "tile counts are small")]
    fn disconnected(&self) -> f64 {
        let total = self.open.iter().filter(|&&o| o).count();
        let mut seen = vec![false; self.open.len()];
        let mut largest = 0;
        for start in 0..self.open.len() {
            if !self.open[start] || seen[start] {
                continue;
            }

            seen[start] = true;
            let (mut size, mut queue) = (0, VecDeque::from([start]));
            while let Some(at) = queue.pop_front() {
                size += 1;
                for next in self.open_neighbours(at) {
                    if !seen[next] {
                        seen[next] = true;
                        queue.push_back(next);
                    }
                }
            }

            largest = largest.max(size);
        }

        if total == 0 {
            1.0
        } else {
            1.0 - f64::from(largest) / total as f64
        }
    }
}
