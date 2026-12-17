//! Caves dug by Langton's ant and its many-coloured relatives.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use super::{DungeonGrid, TileType};
use crate::automaton::{CellularAutomaton, Rule};
use crate::grid_coord_2d::GridCoord2D;
use crate::topology::SquareTopology;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

/// Ruined caves dug by Langton's ants: tiles the ants leave in any colour but the first
/// become floor, so the caves are full of pillars and rubble.
///
/// Each ant reads the colour of its tile, turns by the rule's letter for that colour (`L`
/// left, `R` right), moves the colour on to the next one and steps forward. Langton's
/// original rule `RL` walks a chaotic blob, and longer rules grow other shapes, such as
/// the rounder blobs of `LLRR`. Several ants at random places dig overlapping blobs, and
/// tunnels through the fewest walls join whatever stays apart. An ant that would step
/// onto the border ring stops.
///
/// # Examples
///
/// ```
/// use amaze::dungeon::AntCaves;
///
/// let caves = AntCaves::new(2).with_rule("RL").generate(60, 40);
/// assert!(caves.floor_count() > 400);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AntCaves {
    /// Seed of the ants' start positions and headings.
    seed: u64,
    /// Number of ants.
    ants: usize,
    /// Steps each ant takes, unless it stops at the border first.
    steps: usize,
    /// Turn per colour: `true` for right. Between 2 and 16 colours.
    rule: Vec<bool>,
}

impl AntCaves {
    /// Creates five ants with Langton's rule `RL`, each taking 15,000 steps, that always
    /// dig the same caves for the same seed.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            ants: 5,
            steps: 15_000,
            rule: vec![true, false],
        }
    }

    /// Sets the number of ants; at least 1.
    #[must_use]
    pub fn with_ants(mut self, ants: usize) -> Self {
        self.ants = ants.max(1);
        self
    }

    /// Sets the steps each ant takes.
    #[must_use]
    pub const fn with_steps(mut self, steps: usize) -> Self {
        self.steps = steps;
        self
    }

    /// Sets the rule: one letter per colour, `L` to turn left and `R` to turn right on a
    /// tile of that colour, for example `RL` (Langton's ant) or `LLRR`.
    ///
    /// # Panics
    ///
    /// Panics unless the rule has 2 to 16 letters, all `L` or `R`.
    #[must_use]
    pub fn with_rule(mut self, rule: &str) -> Self {
        assert!((2..=16).contains(&rule.len()), "a rule has 2 to 16 letters");
        self.rule = rule
            .chars()
            .map(|c| match c {
                'R' => true,
                'L' => false,
                _ => panic!("rules use only L and R"),
            })
            .collect();
        self
    }

    /// Lets the ants dig on a `width × height` map and joins their caves. Maps under 5
    /// tiles on a side stay solid.
    #[must_use]
    pub fn generate(&self, width: usize, height: usize) -> DungeonGrid {
        let mut dungeon = DungeonGrid::new(width, height);
        if width < 5 || height < 5 {
            return dungeon;
        }

        // The automaton covers the inside only, so joining tunnels cannot open the border.
        let dug = self.dig(width, height);
        let (inner_width, inner_height) = (width - 2, height - 2);
        let tile = |cell: usize| GridCoord2D::new(cell % inner_width + 1, cell / inner_width + 1);
        let mut walls = CellularAutomaton::new(
            SquareTopology::new(inner_width, inner_height),
            Rule::FOUR_FIVE,
        );
        for cell in 0..inner_width * inner_height {
            let at = tile(cell);
            walls.set_alive(cell, !dug[at.y * width + at.x]);
        }

        walls.connect_open_regions();
        for cell in (0..inner_width * inner_height).filter(|&c| !walls.is_alive(c)) {
            dungeon.set(tile(cell), TileType::Floor);
        }

        dungeon.place_walls();

        dungeon
    }

    /// Runs the ants one step each in turn and returns which tiles they walked over.
    fn dig(&self, width: usize, height: usize) -> Vec<bool> {
        let mut rng = StdRng::seed_from_u64(self.seed);
        let mut colour = vec![0_usize; width * height];
        let mut dug = vec![false; width * height];
        let mut ants: Vec<Ant> = (0..self.ants)
            .map(|_| Ant {
                x: rng.random_range(1..width - 1),
                y: rng.random_range(1..height - 1),
                heading: rng.random_range(0..4),
                walking: true,
            })
            .collect();

        for _ in 0..self.steps {
            for ant in ants.iter_mut().filter(|a| a.walking) {
                let cell = ant.y * width + ant.x;
                ant.heading = (ant.heading + if self.rule[colour[cell]] { 1 } else { 3 }) % 4;
                colour[cell] = (colour[cell] + 1) % self.rule.len();
                dug[cell] = colour[cell] != 0;
                ant.step(width, height);
            }
        }

        dug
    }
}

#[cfg(feature = "std")]
impl Default for AntCaves {
    fn default() -> Self {
        Self::new(rand::random())
    }
}

/// One ant: where it stands, where it faces, and whether it still walks.
#[derive(Debug, Clone, Copy)]
struct Ant {
    /// Column.
    x: usize,
    /// Row.
    y: usize,
    /// Heading: 0 north, 1 east, 2 south, 3 west.
    heading: usize,
    /// Whether the ant still walks; it stops before stepping onto the border ring.
    walking: bool,
}

impl Ant {
    /// Steps forward, or stops when that would reach the border ring.
    fn step(&mut self, width: usize, height: usize) {
        let (x, y) = match self.heading {
            0 => (self.x, self.y - 1),
            1 => (self.x + 1, self.y),
            2 => (self.x, self.y + 1),
            _ => (self.x - 1, self.y),
        };

        if x == 0 || y == 0 || x + 1 == width || y + 1 == height {
            self.walking = false;
        } else {
            (self.x, self.y) = (x, y);
        }
    }
}
