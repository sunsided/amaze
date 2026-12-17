//! MAP-Elites over lock-and-key dungeon missions.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use crate::dungeon::{CyclicDungeon, CyclicLayout, Mission};
use evolutionary_planning::map_elites::{Config, Grid, MapElites};
use evolutionary_planning::operators::real::{Bounds, Clamp, Gaussian};
use evolutionary_planning::operators::{NoCrossover, Variation};
use evolutionary_planning::{Limits, SplitMix64};
use rand::SeedableRng;
use rand::rngs::StdRng;

/// A property of a mission, between 0 and 1, that the archive spreads its dungeons along.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MissionMeasure {
    /// Rooms among the macro cells: how much of the grid the dungeon fills.
    Rooms,
    /// Locked doors per room after the entrance: how much the player must backtrack for
    /// keys.
    Locks,
    /// Rooms on the way from entrance to goal, among all rooms: 1 for a corridor of rooms,
    /// low for a sprawl of side branches.
    Linearity,
}

/// A dungeon the search kept: its layout, where it lies along the two measures, and how
/// far its room count is from the target.
#[derive(Debug, Clone)]
pub struct MissionElite {
    /// The dungeon: tiles, rooms, start, goal, locked doors and key rooms.
    pub layout: CyclicLayout,
    /// The mission's value of each measure, in the order given to
    /// [`MissionExplorer::new`].
    pub measures: [f64; 2],
    /// Distance of the room count from the target, as a share of the target; the search
    /// minimises it.
    pub cost: f64,
}

/// Explores lock-and-key dungeons with MAP-Elites, after Viana, Pereira and Toledo's
/// *Illuminating the Space of Dungeon Maps, Locked-door Missions and Enemy Placement*
/// (2022).
///
/// A genome is a vector of genes in `0..=1` that grows a tree of rooms on a grid of
/// macro cells: the entrance, how many rooms to try, and per room the room it hangs off,
/// the side, whether its door is locked and which earlier room holds the key. Keys always
/// lie before their locks, so every dungeon can be completed; the goal is the room
/// farthest from the entrance. The archive keeps, for each combination of the two
/// measures, the dungeon whose room count is closest to the designer's target, and lays
/// each one out like a [`CyclicDungeon`].
///
/// Needs the `evolve` feature.
///
/// # Examples
///
/// ```
/// use amaze::evolve::{MissionExplorer, MissionMeasure};
///
/// let elites = MissionExplorer::new(5, 4, [MissionMeasure::Locks, MissionMeasure::Linearity])
///     .with_target_rooms(12)
///     .with_evaluations(300)
///     .run(1);
/// assert!(elites.len() > 5);
/// assert!(elites.iter().all(|e| e.layout.keys.len() == e.layout.doors.len()));
/// ```
#[derive(Debug, Clone, Copy)]
pub struct MissionExplorer {
    /// Macro cells per row.
    cols: usize,
    /// Macro rows.
    rows: usize,
    /// The two measures spanning the archive.
    measures: [MissionMeasure; 2],
    /// The room count the search prefers.
    target_rooms: usize,
    /// Cells of the archive along each measure.
    bins: usize,
    /// Number of missions to decode and measure.
    evaluations: u64,
}

impl MissionExplorer {
    /// Creates an explorer on `cols × rows` macro cells along `measures`, targeting half
    /// the cells as rooms, with 8 × 8 archive cells and 1,000 evaluations.
    ///
    /// # Panics
    ///
    /// Panics when `cols` or `rows` is below 2.
    #[must_use]
    pub fn new(cols: usize, rows: usize, measures: [MissionMeasure; 2]) -> Self {
        assert!(
            cols >= 2 && rows >= 2,
            "a mission needs at least 2 × 2 macro cells"
        );

        Self {
            cols,
            rows,
            measures,
            target_rooms: (cols * rows / 2).max(2),
            bins: 8,
            evaluations: 1_000,
        }
    }

    /// Sets the room count the search prefers; at least 2.
    #[must_use]
    pub fn with_target_rooms(mut self, rooms: usize) -> Self {
        self.target_rooms = rooms.max(2);
        self
    }

    /// Sets the number of archive cells along each measure; at least 1.
    #[must_use]
    pub fn with_bins(mut self, bins: usize) -> Self {
        self.bins = bins.max(1);
        self
    }

    /// Sets the number of missions to decode and measure.
    #[must_use]
    pub const fn with_evaluations(mut self, evaluations: u64) -> Self {
        self.evaluations = evaluations;
        self
    }

    /// Runs the search, seeded with `seed`, and returns the archive's dungeons, ordered by
    /// archive cell. Room shapes come from the same seed.
    #[must_use]
    pub fn run(&self, seed: u64) -> Vec<MissionElite> {
        let bounds = Bounds::uniform(Mission::gene_count(self.cols, self.rows), 0.0, 1.0);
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
            let mission = Mission::from_genes(self.cols, self.rows, genome);
            descriptor.copy_from_slice(&self.measures.map(|m| measure(&mission, m)));
            self.cost(&mission)
        };
        let grid = Grid::new(vec![0.0; 2], vec![1.0; 2], vec![self.bins; 2]);
        let outcome = search.run(
            &mut problem,
            grid,
            &mut Limits::evaluations(self.evaluations),
            &mut (),
            &mut SplitMix64::new(seed),
        );

        let rooms = CyclicDungeon::new(seed);
        let mut rng = StdRng::seed_from_u64(seed);
        outcome
            .archive
            .elites()
            .map(|(_, elite)| {
                let mission = Mission::from_genes(self.cols, self.rows, &elite.genome);
                MissionElite {
                    layout: rooms.layout(&mission, &mut rng, &mut ()),
                    measures: [elite.descriptor[0], elite.descriptor[1]],
                    cost: elite.cost,
                }
            })
            .collect()
    }

    /// Returns how far the mission's room count is from the target, as a share of it.
    #[expect(clippy::cast_precision_loss, reason = "room counts are small")]
    fn cost(&self, mission: &Mission) -> f64 {
        rooms(mission).abs_diff(self.target_rooms) as f64 / self.target_rooms as f64
    }
}

/// Returns the number of rooms of `mission`.
fn rooms(mission: &Mission) -> usize {
    mission.occupied.iter().filter(|&&o| o).count()
}

/// Returns the value of `measure` for `mission`, between 0 and 1.
#[expect(clippy::cast_precision_loss, reason = "room counts are small")]
fn measure(mission: &Mission, measure: MissionMeasure) -> f64 {
    let rooms = rooms(mission);
    let share = |count: usize, of: usize| {
        if of == 0 {
            0.0
        } else {
            count as f64 / of as f64
        }
    };

    match measure {
        MissionMeasure::Rooms => share(rooms, mission.occupied.len()),
        MissionMeasure::Locks => share(mission.keys.len(), rooms.saturating_sub(1)),
        MissionMeasure::Linearity => share(path_rooms(mission), rooms),
    }
}

/// Returns the number of rooms on the way from the entrance to the goal, both included.
fn path_rooms(mission: &Mission) -> usize {
    let parent_of = |cell: usize| mission.links.iter().find(|l| l.b == cell).map(|l| l.a);
    let mut count = 1;
    let mut at = mission.goal;
    while let Some(parent) = parent_of(at) {
        count += 1;
        at = parent;
    }

    count
}
