//! Cellular-automaton caves with region repair.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use super::{DungeonGenerationStep, DungeonGenerationVisitor, DungeonGrid, TileType};
use crate::automaton::{CellularAutomaton, Rule};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use crate::topology::Square8Topology;

/// How a cave's separate open regions become one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaveRepair {
    /// Tunnel from the largest region to the others, each time through the fewest walls.
    Connect,
    /// Fill every region but the largest.
    KeepLargest,
}

/// Cellular-automaton caves (`RogueBasin`, and Wolverson's tutorial): fill the map at random,
/// smooth it with a cave rule over the eight neighbours ([`Rule::FOUR_FIVE`] by default: a
/// wall stays with four or more wall neighbours, an open tile walls up with five or more), then
/// make the open regions one by tunnelling or by keeping the largest. The ring of tiles just
/// inside the map's border stays solid while smoothing.
///
/// On other topologies, such as hexagons, use [`CellularAutomaton`] directly with the same
/// rule and repair methods.
///
/// # Examples
///
/// ```
/// use amaze::dungeon::{CaveDungeon, CaveRepair};
///
/// let dungeon = CaveDungeon::new(3).with_repair(CaveRepair::KeepLargest).generate(60, 40);
/// let exit = dungeon.exit().unwrap();
/// assert_eq!(dungeon.reachable_floors(exit).len(), dungeon.floor_count());
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CaveDungeon {
    /// Seed of the random number generator.
    seed: u64,
    /// Share of tiles that start as wall, `0..=1`.
    fill: f64,
    /// Smoothing generations at most.
    generations: usize,
    /// The smoothing rule; alive cells are walls.
    rule: Rule,
    /// How the open regions become one.
    repair: CaveRepair,
}

impl CaveDungeon {
    /// Creates a generator with 45 % fill, 5 generations of [`Rule::FOUR_FIVE`] and tunnelling
    /// repair that always produces the same cave for the same seed.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            fill: 0.45,
            generations: 5,
            rule: Rule::FOUR_FIVE,
            repair: CaveRepair::Connect,
        }
    }

    #[cfg(feature = "std")]
    /// Creates a generator with a random seed.
    #[must_use]
    pub fn new_random() -> Self {
        Self::new(rand::random())
    }

    /// Sets the share of tiles that start as wall; values outside `0..=1` are clamped.
    ///
    /// # Panics
    ///
    /// Panics when `fill` is NaN.
    #[must_use]
    pub const fn with_fill(mut self, fill: f64) -> Self {
        assert!(!fill.is_nan(), "the fill must be a number");
        self.fill = fill.clamp(0.0, 1.0);
        self
    }

    /// Sets the number of smoothing generations; smoothing stops early once stable.
    #[must_use]
    pub const fn with_generations(mut self, generations: usize) -> Self {
        self.generations = generations;
        self
    }

    /// Sets the smoothing rule; alive cells are walls, so births wall up open tiles.
    #[must_use]
    pub const fn with_rule(mut self, rule: Rule) -> Self {
        self.rule = rule;
        self
    }

    /// Sets how the open regions become one.
    #[must_use]
    pub const fn with_repair(mut self, repair: CaveRepair) -> Self {
        self.repair = repair;
        self
    }

    /// Generates a cave `width` × `height` tiles large.
    #[must_use]
    pub fn generate(&self, width: usize, height: usize) -> DungeonGrid {
        self.generate_with(width, height, &mut ())
    }

    /// Generates a cave and reports its floors in flood order from the first floor, walls,
    /// the exit (the farthest floor) and completion to `visitor`.
    pub fn generate_with<V: DungeonGenerationVisitor>(
        &self,
        width: usize,
        height: usize,
        visitor: &mut V,
    ) -> DungeonGrid {
        let mut dungeon = DungeonGrid::new(width, height);
        if width >= 5 && height >= 5 {
            let automaton = self.grow(width - 2, height - 2);
            for cell in (0..automaton.alive().len()).filter(|&cell| !automaton.is_alive(cell)) {
                let coord = GridCoord2D::new(cell % (width - 2) + 1, cell / (width - 2) + 1);
                dungeon.set(coord, TileType::Floor);
            }
        }

        finish(&mut dungeon, visitor);
        dungeon
    }

    /// Runs the automaton on the `width` × `height` inside of the map, keeping its outer
    /// ring solid, and repairs the regions.
    fn grow(&self, width: usize, height: usize) -> CellularAutomaton<Square8Topology> {
        let mut automaton = CellularAutomaton::random(
            Square8Topology::new(width, height),
            self.rule,
            self.seed,
            self.fill,
        );
        let ring: Vec<usize> = (0..width * height)
            .filter(|&cell| {
                let (x, y) = (cell % width, cell / width);
                x == 0 || y == 0 || x + 1 == width || y + 1 == height
            })
            .collect();
        let seal = |automaton: &mut CellularAutomaton<Square8Topology>| {
            for &cell in &ring {
                automaton.set_alive(cell, true);
            }
        };

        seal(&mut automaton);
        for _ in 0..self.generations {
            if automaton.step().is_empty() {
                break;
            }
            seal(&mut automaton);
        }

        match self.repair {
            CaveRepair::Connect => automaton.connect_open_regions(),
            CaveRepair::KeepLargest => automaton.keep_largest_open_region(),
        }

        automaton
    }
}

#[cfg(feature = "std")]
impl Default for CaveDungeon {
    fn default() -> Self {
        Self::new_random()
    }
}

/// Reports the floors in flood order from the first floor, places and reports walls, sets
/// the exit to the farthest floor and reports completion.
fn finish<V: DungeonGenerationVisitor>(dungeon: &mut DungeonGrid, visitor: &mut V) {
    let first = (0..dungeon.height())
        .flat_map(|y| (0..dungeon.width()).map(move |x| GridCoord2D::new(x, y)))
        .find(|&coord| dungeon.get(coord) == Some(TileType::Floor));
    let order = first
        .map(|first| dungeon.reachable_floors(first))
        .unwrap_or_default();
    for &coord in &order {
        visitor.on_step(&DungeonGenerationStep::PlaceFloor { coord });
    }

    dungeon.place_walls8();
    for y in 0..dungeon.height() {
        for x in 0..dungeon.width() {
            let coord = GridCoord2D::new(x, y);
            if dungeon.get(coord) == Some(TileType::Wall) {
                visitor.on_step(&DungeonGenerationStep::PlaceWall { coord });
            }
        }
    }

    if let Some(&exit) = order.last() {
        dungeon.set_exit(exit);
        visitor.on_step(&DungeonGenerationStep::SetExit { coord: exit });
    }

    visitor.on_step(&DungeonGenerationStep::Complete);
}
