//! Caves, islands and cell walls from thresholded coherent noise.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use super::caves::CaveRepair;
use super::drunkard::{finish, keep_reachable};
use super::{DungeonGenerationVisitor, DungeonGrid, TileType};
use crate::automaton::{CellularAutomaton, Rule};
use crate::grid_coord_2d::GridCoord2D;
use crate::noise::Noise;
use crate::topology::SquareTopology;

/// The noise a [`NoiseCaves`] thresholds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiseKind {
    /// Perlin gradient noise: blobby caves.
    Perlin,
    /// Simplex noise: like Perlin, with fewer axis-aligned artefacts.
    Simplex,
    /// Worley `F2 − F1`: open cells with walls along their borders.
    WorleyEdges,
}

/// Noise caves: sample fractal noise (optionally domain-warped for swirls), make every tile
/// above a threshold floor, then join the open regions by tunnelling or by keeping the
/// largest. A one-tile ring along the map's border stays solid.
///
/// # Examples
///
/// ```
/// use amaze::dungeon::{NoiseCaves, NoiseKind};
///
/// let dungeon = NoiseCaves::new(2, NoiseKind::Simplex).with_warp(4.0).generate(60, 40);
/// let exit = dungeon.exit().unwrap();
/// assert_eq!(dungeon.reachable_floors(exit).len(), dungeon.floor_count());
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoiseCaves {
    /// Seed of the noise.
    seed: u64,
    /// The noise to threshold.
    kind: NoiseKind,
    /// Noise cycles per tile of the first octave.
    frequency: f64,
    /// Fractal octaves of Perlin and simplex noise, at least 1; Worley edges use one layer.
    octaves: usize,
    /// Tiles whose noise lies above this become floor.
    threshold: f64,
    /// Strength of the domain warp in tiles; 0 disables it.
    warp: f64,
    /// How the open regions become one.
    repair: CaveRepair,
}

impl NoiseCaves {
    /// Creates a generator for `kind` with frequency 0.08, three octaves, no warp and
    /// tunnelling repair. The threshold is 0 for Perlin and simplex noise (about half the
    /// map open) and 0.12 for Worley edges (thin walls).
    #[must_use]
    pub const fn new(seed: u64, kind: NoiseKind) -> Self {
        Self {
            seed,
            kind,
            frequency: 0.08,
            octaves: 3,
            threshold: if matches!(kind, NoiseKind::WorleyEdges) {
                0.12
            } else {
                0.0
            },
            warp: 0.0,
            repair: CaveRepair::Connect,
        }
    }

    /// Sets the frequency of the first octave in noise cycles per tile.
    ///
    /// # Panics
    ///
    /// Panics unless `frequency` is positive and finite.
    #[must_use]
    pub fn with_frequency(mut self, frequency: f64) -> Self {
        assert!(
            frequency.is_finite() && frequency > 0.0,
            "the frequency must be positive"
        );
        self.frequency = frequency;
        self
    }

    /// Sets the number of fractal octaves of Perlin and simplex noise; zero counts as one.
    /// [`NoiseKind::WorleyEdges`] always samples a single layer, since summed edge fields
    /// blur the cell walls away.
    #[must_use]
    pub const fn with_octaves(mut self, octaves: usize) -> Self {
        self.octaves = octaves;
        self
    }

    /// Sets the threshold above which tiles become floor.
    ///
    /// # Panics
    ///
    /// Panics when `threshold` is NaN.
    #[must_use]
    pub const fn with_threshold(mut self, threshold: f64) -> Self {
        assert!(!threshold.is_nan(), "the threshold must be a number");
        self.threshold = threshold;
        self
    }

    /// Sets the domain-warp strength in tiles: samples are shifted by a second noise field,
    /// which swirls the shapes.
    ///
    /// # Panics
    ///
    /// Panics unless `warp` is finite.
    #[must_use]
    pub fn with_warp(mut self, warp: f64) -> Self {
        assert!(warp.is_finite(), "the warp must be finite");
        self.warp = warp;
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

    /// Generates a cave and reports the floors row by row, walls, the exit (the floor
    /// farthest from the first) and completion to `visitor`.
    pub fn generate_with<V: DungeonGenerationVisitor>(
        &self,
        width: usize,
        height: usize,
        visitor: &mut V,
    ) -> DungeonGrid {
        let mut dungeon = DungeonGrid::new(width, height);
        if width < 3 || height < 3 {
            finish(&mut dungeon, None, visitor);
            return dungeon;
        }

        let automaton = self.repaired(width, height);
        let floors: Vec<GridCoord2D> = (0..width * height)
            .filter(|&cell| !automaton.is_alive(cell))
            .map(|cell| GridCoord2D::new(cell % width, cell / width))
            .collect();
        floors
            .iter()
            .for_each(|&coord| dungeon.set(coord, TileType::Floor));

        let exit = floors
            .first()
            .and_then(|&start| keep_reachable(&mut dungeon, start, &floors, visitor));
        finish(&mut dungeon, exit, visitor);
        dungeon
    }

    /// Thresholds the noise into an automaton (walls alive), border ring solid, and joins
    /// its open regions. The automaton only holds the cells for its region repair; its rule
    /// is never stepped.
    fn repaired(&self, width: usize, height: usize) -> CellularAutomaton<SquareTopology> {
        let noise = Noise::new(self.seed);
        let mut automaton =
            CellularAutomaton::new(SquareTopology::new(width, height), Rule::FOUR_FIVE);
        for cell in 0..width * height {
            let (x, y) = (cell % width, cell / width);
            let border = x == 0 || y == 0 || x + 1 == width || y + 1 == height;
            let open = !border && self.sample(&noise, tile(x), tile(y)) > self.threshold;
            automaton.set_alive(cell, !open);
        }

        match self.repair {
            CaveRepair::Connect => automaton.connect_open_regions(),
            CaveRepair::KeepLargest => automaton.keep_largest_open_region(),
        }

        automaton
    }

    /// Returns the fractal noise at tile `(x, y)`, after the domain warp.
    fn sample(&self, noise: &Noise, x: f64, y: f64) -> f64 {
        let f = self.frequency;
        let (x, y) = if self.warp == 0.0 {
            (x, y)
        } else {
            let dx = noise.perlin(x * f + 5.2, y * f + 1.3);
            let dy = noise.perlin(x * f + 9.7, y * f + 4.1);
            (self.warp.mul_add(dx, x), self.warp.mul_add(dy, y))
        };

        match self.kind {
            NoiseKind::Perlin => noise.fractal(x * f, y * f, self.octaves, Noise::perlin),
            NoiseKind::Simplex => noise.fractal(x * f, y * f, self.octaves, Noise::simplex),
            NoiseKind::WorleyEdges => {
                let (f1, f2) = noise.worley(x * f, y * f);
                f2 - f1
            }
        }
    }
}

/// Converts a tile coordinate to a noise coordinate.
fn tile(value: usize) -> f64 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "tile coordinates are far below 2^52"
    )]
    let value = value as f64;

    value
}
