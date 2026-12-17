//! Labyrinths grown by the Gray-Scott reaction-diffusion system.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use super::{DungeonGrid, TileType};
use crate::automaton::{CellularAutomaton, Rule};
use crate::grid_coord_2d::GridCoord2D;
use crate::topology::SquareTopology;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

/// Organic, fingerprint-like labyrinths from the Gray-Scott reaction-diffusion system
/// (Pearson's *Complex Patterns in a Simple System*, 1993; labyrinths as in Hagberg and
/// Meron, 1994).
///
/// Two chemicals spread over a torus: `u` is fed in everywhere, `v` eats it and decays.
/// Seeded with random specks of `v`, the system settles into winding stripes of `v` at
/// `feed` 0.029 and `kill` 0.057, the labyrinth regime. The stripes become walls and the
/// gaps between them corridors; the ring of tiles at the map's border stays solid, and
/// tunnels through the fewest walls join the corridors into one cave.
///
/// Integration uses fixed explicit Euler steps in `f64`, so a seed gives the same map on
/// every platform. The cost grows with `steps × width × height`; the default 3,000 steps
/// take a few hundred milliseconds on an 80 × 50 map in a release build.
///
/// # Examples
///
/// ```
/// use amaze::dungeon::ReactionDiffusion;
///
/// let maze = ReactionDiffusion::new(1).with_steps(1_500).generate(40, 30);
/// assert!(maze.floor_count() > 300);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReactionDiffusion {
    /// Seed of the specks of `v` the system starts from.
    seed: u64,
    /// Integration steps.
    steps: usize,
    /// Rate at which `u` is fed in.
    feed: f64,
    /// Rate at which `v` decays, on top of the feed.
    kill: f64,
}

/// Diffusion rate of `u`.
const DIFFUSE_U: f64 = 0.16;

/// Diffusion rate of `v`.
const DIFFUSE_V: f64 = 0.08;

/// Concentration of `v` above which a tile becomes wall.
const WALL_LEVEL: f64 = 0.2;

impl ReactionDiffusion {
    /// Creates a generator in the labyrinth regime with 3,000 steps that always builds the
    /// same map for the same seed.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            steps: 3_000,
            feed: 0.029,
            kill: 0.057,
        }
    }

    /// Sets the number of integration steps; fewer leave the stripes unfinished.
    #[must_use]
    pub const fn with_steps(mut self, steps: usize) -> Self {
        self.steps = steps;
        self
    }

    /// Sets the feed and kill rates, each clamped to `0..=0.1`. Near the defaults the
    /// stripes stay labyrinthine; elsewhere they break into spots or die out.
    ///
    /// # Panics
    ///
    /// Panics when either rate is NaN.
    #[must_use]
    pub fn with_rates(mut self, feed: f64, kill: f64) -> Self {
        assert!(
            !feed.is_nan() && !kill.is_nan(),
            "the rates must be numbers"
        );
        (self.feed, self.kill) = (feed.clamp(0.0, 0.1), kill.clamp(0.0, 0.1));
        self
    }

    /// Grows the pattern on a `width × height` map and carves it: stripes are walls, gaps
    /// are floor joined into one cave. Maps under 3 tiles on a side stay solid.
    #[must_use]
    pub fn generate(&self, width: usize, height: usize) -> DungeonGrid {
        let mut dungeon = DungeonGrid::new(width, height);
        if width < 3 || height < 3 {
            return dungeon;
        }

        let v = self.grow(width, height);
        let mut walls = CellularAutomaton::new(SquareTopology::new(width, height), Rule::FOUR_FIVE);
        for (cell, &level) in v.iter().enumerate() {
            let (x, y) = (cell % width, cell / width);
            let border = x == 0 || y == 0 || x + 1 == width || y + 1 == height;
            walls.set_alive(cell, border || level > WALL_LEVEL);
        }

        walls.connect_open_regions();
        for cell in (0..width * height).filter(|&c| !walls.is_alive(c)) {
            dungeon.set(
                GridCoord2D::new(cell % width, cell / width),
                TileType::Floor,
            );
        }

        dungeon.place_walls();

        dungeon
    }

    /// Integrates the system on a `width × height` torus and returns `v` per tile.
    fn grow(&self, width: usize, height: usize) -> Vec<f64> {
        let cells = width * height;
        let (mut u, mut v) = (vec![1.0; cells], vec![0.0; cells]);
        let mut rng = StdRng::seed_from_u64(self.seed);
        // Specks of 3 × 3 tiles: single tiles of `v` decay before they can spread.
        for _ in 0..(cells / 60).max(1) {
            let (cx, cy) = (rng.random_range(0..width), rng.random_range(0..height));
            for (dx, dy) in (0..9).map(|i| (i % 3, i / 3)) {
                let cell = (cy + dy) % height * width + (cx + dx) % width;
                (u[cell], v[cell]) = (0.5, 0.25);
            }
        }

        let (mut next_u, mut next_v) = (u.clone(), v.clone());
        for _ in 0..self.steps {
            for cell in 0..cells {
                let (lu, lv) = (
                    laplacian(&u, width, height, cell),
                    laplacian(&v, width, height, cell),
                );
                let reaction = u[cell] * v[cell] * v[cell];
                next_u[cell] = u[cell] + DIFFUSE_U * lu - reaction + self.feed * (1.0 - u[cell]);
                next_v[cell] =
                    v[cell] + DIFFUSE_V * lv + reaction - (self.kill + self.feed) * v[cell];
            }

            core::mem::swap(&mut u, &mut next_u);
            core::mem::swap(&mut v, &mut next_v);
        }

        v
    }
}

#[cfg(feature = "std")]
impl Default for ReactionDiffusion {
    fn default() -> Self {
        Self::new(rand::random())
    }
}

/// Returns the nine-point Laplacian of `field` at `cell` on a torus: neighbours weigh
/// 0.2, diagonals 0.05, the cell itself −1.
fn laplacian(field: &[f64], width: usize, height: usize, cell: usize) -> f64 {
    let (x, y) = (cell % width, cell / width);
    let (left, right) = ((x + width - 1) % width, (x + 1) % width);
    let (up, down) = ((y + height - 1) % height, (y + 1) % height);
    let at = |x: usize, y: usize| field[y * width + x];
    let sides = at(left, y) + at(right, y) + at(x, up) + at(x, down);
    let corners = at(left, up) + at(right, up) + at(left, down) + at(right, down);

    0.2 * sides + 0.05 * corners - field[cell]
}
