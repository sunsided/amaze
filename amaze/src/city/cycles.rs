//! TRON light cycles: riders leave trails that form a circuit-like road network.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use super::{CityGrid, CityTile, RoadClass, SLOTS};
use crate::collections::VecDeque;
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

/// A rider waiting to start.
#[derive(Debug, Clone, Copy)]
struct Cycle {
    /// Where the rider starts; already part of a trail.
    at: GridCoord2D,
    /// Heading as a slot: 0 north, 1 east, 2 south, 3 west.
    heading: usize,
    /// How many branchings led to this rider; the first rider has depth 0.
    depth: usize,
}

/// TRON light cycles: a first rider starts in the middle of the map; every rider rides
/// straight, turns 90° by chance once it has ridden a minimum run, and now and then spawns
/// a rider heading off sideways; when no branch is waiting, the next rider branches off a
/// random trail tile. A rider stops on reaching a trail (joining it), the
/// map's edge, or a tile beside a trail, so trails never run alongside each other. Trails
/// become roads: the first an arterial, its branches streets, and deeper branches alleys.
///
/// Every rider starts on a trail and only ever extends it, so the network is connected.
///
/// # Examples
///
/// ```
/// use amaze::city::LightCycles;
///
/// let city = LightCycles::new(1).generate(64, 48);
/// let graph = city.road_graph();
/// assert!(graph.edges.len() > 20);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightCycles {
    /// Seed of the random number generator.
    seed: u64,
    /// Number of riders, the first included.
    cycles: usize,
    /// Chance per step to turn once the minimum run is ridden.
    turn_chance: f64,
    /// Chance per step to spawn a rider heading off sideways.
    branch_chance: f64,
    /// Steps a rider goes straight before it may turn.
    min_run: usize,
}

impl LightCycles {
    /// Creates a generator with 60 riders, a 10 % turn chance after runs of 4 tiles and a
    /// 6 % branch chance, that always draws the same trails for the same seed.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            cycles: 60,
            turn_chance: 0.1,
            branch_chance: 0.06,
            min_run: 4,
        }
    }

    /// Sets the number of riders, the first included.
    #[must_use]
    pub const fn with_cycles(mut self, cycles: usize) -> Self {
        self.cycles = cycles;
        self
    }

    /// Sets the chances per step to turn and to branch; each is clamped to `0..=1`.
    ///
    /// # Panics
    ///
    /// Panics when either chance is NaN.
    #[must_use]
    pub fn with_chances(mut self, turn: f64, branch: f64) -> Self {
        assert!(
            !turn.is_nan() && !branch.is_nan(),
            "the chances must be numbers"
        );
        self.turn_chance = turn.clamp(0.0, 1.0);
        self.branch_chance = branch.clamp(0.0, 1.0);
        self
    }

    /// Sets the steps a rider goes straight before it may turn.
    #[must_use]
    pub const fn with_min_run(mut self, min_run: usize) -> Self {
        self.min_run = min_run;
        self
    }

    /// Generates trails on a map `width` × `height` tiles large.
    #[must_use]
    pub fn generate(&self, width: usize, height: usize) -> CityGrid {
        let mut city = CityGrid::new(width, height);
        if width < 3 || height < 3 || self.cycles == 0 {
            return city;
        }

        let mut rng = StdRng::seed_from_u64(self.seed);
        let start = GridCoord2D::new(width / 2, height / 2);
        city.set(start, CityTile::Road(class(0)));
        let mut queue = VecDeque::from([Cycle {
            at: start,
            heading: rng.random_range(0..SLOTS),
            depth: 0,
        }]);

        let mut trail = vec![(start, 0)];
        for _ in 0..self.cycles {
            let cycle = queue
                .pop_front()
                .unwrap_or_else(|| respawn(&trail, &mut rng));
            self.ride(&mut city, cycle, &mut queue, &mut trail, &mut rng);
        }

        city
    }

    /// Rides `cycle` until it stops, laying its trail (recorded in `trail` with its depth)
    /// and queueing its branches.
    fn ride(
        &self,
        city: &mut CityGrid,
        cycle: Cycle,
        queue: &mut VecDeque<Cycle>,
        trail: &mut Vec<(GridCoord2D, usize)>,
        rng: &mut StdRng,
    ) {
        let Cycle {
            mut at,
            mut heading,
            depth,
        } = cycle;
        let mut run = 0;
        while let Some(next) = city.neighbour(at, heading) {
            if city.get(next).and_then(CityTile::road).is_some() || !is_clear(city, next, heading) {
                return;
            }

            city.set(next, CityTile::Road(class(depth)));
            trail.push((next, depth));
            at = next;
            run += 1;
            if rng.random_bool(self.branch_chance) {
                let side = (heading + if rng.random_bool(0.5) { 1 } else { 3 }) % SLOTS;
                queue.push_back(Cycle {
                    at,
                    heading: side,
                    depth: depth + 1,
                });
            }

            if run >= self.min_run && rng.random_bool(self.turn_chance) {
                heading = (heading + if rng.random_bool(0.5) { 1 } else { 3 }) % SLOTS;
                run = 0;
            }
        }
    }
}

#[cfg(feature = "std")]
impl Default for LightCycles {
    fn default() -> Self {
        Self::new(rand::random())
    }
}

/// Returns a rider branching off a random tile of `trail` in a random direction, for when
/// no branch is waiting.
fn respawn(trail: &[(GridCoord2D, usize)], rng: &mut StdRng) -> Cycle {
    let (at, depth) = trail[rng.random_range(0..trail.len())];

    Cycle {
        at,
        heading: rng.random_range(0..SLOTS),
        depth: depth + 1,
    }
}

/// Returns whether `tile`, entered while heading `heading`, is off the map's edge ring and
/// has no trail on either side, so the new trail would not run alongside another.
fn is_clear(city: &CityGrid, tile: GridCoord2D, heading: usize) -> bool {
    let inside =
        tile.x > 0 && tile.y > 0 && tile.x + 1 < city.width() && tile.y + 1 < city.height();
    let beside_trail = [(heading + 1) % SLOTS, (heading + 3) % SLOTS]
        .into_iter()
        .filter_map(|side| city.neighbour(tile, side))
        .any(|side| city.get(side).and_then(CityTile::road).is_some());

    inside && !beside_trail
}

/// Returns the road class of a trail ridden after `depth` branchings.
const fn class(depth: usize) -> RoadClass {
    match depth {
        0 => RoadClass::Arterial,
        1 => RoadClass::Street,
        _ => RoadClass::Alley,
    }
}
