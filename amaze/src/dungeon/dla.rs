//! Diffusion-limited aggregation caves: walkers stick where they meet the cave.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use super::drunkard::{finish, keep_reachable, paint, share, stagger};
use super::{DungeonGenerationVisitor, DungeonGrid, Symmetry, TileType};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

/// How walkers move until they stick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aggregation {
    /// Walkers start anywhere and stagger until they bump into the cave, then dig where
    /// they stand.
    WalkInwards,
    /// Walkers start in the middle of the cave and stagger until they leave it, then dig
    /// the tile they stepped onto.
    WalkOutwards,
    /// Walkers start anywhere and head straight for the centre, digging where they stand
    /// when the next step would enter the cave.
    CentralAttractor,
}

/// Diffusion-limited aggregation caves (Herbert Wolverson's roguelike tutorial): a small
/// seed cave in the middle grows one tile (or brush) at a time where walkers meet it, which
/// gives coral-like branches. Every dug tile touches the cave, so it stays connected; mirror
/// images that land apart are removed.
///
/// # Examples
///
/// ```
/// use amaze::dungeon::{Aggregation, DiffusionLimitedAggregation};
///
/// let dungeon = DiffusionLimitedAggregation::new(5, Aggregation::CentralAttractor).generate(50, 30);
/// let exit = dungeon.exit().unwrap();
/// assert_eq!(dungeon.reachable_floors(exit).len(), dungeon.floor_count());
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiffusionLimitedAggregation {
    /// Seed of the random number generator.
    seed: u64,
    /// How walkers move.
    aggregation: Aggregation,
    /// Share of the map to dig, `0..=1`.
    floor_share: f64,
    /// Side of the square brush in tiles, at least 1.
    brush: usize,
    /// Mirroring of dug tiles.
    symmetry: Symmetry,
}

impl DiffusionLimitedAggregation {
    /// Creates a generator that digs a quarter of the map with a one-tile brush and no
    /// mirroring, always the same cave for the same seed.
    #[must_use]
    pub const fn new(seed: u64, aggregation: Aggregation) -> Self {
        Self {
            seed,
            aggregation,
            floor_share: 0.25,
            brush: 1,
            symmetry: Symmetry::None,
        }
    }

    /// Creates Wolverson's "insectoid" preset: a central attractor with a two-tile brush,
    /// mirrored left to right.
    #[must_use]
    pub const fn insectoid(seed: u64) -> Self {
        Self::new(seed, Aggregation::CentralAttractor)
            .with_brush(2)
            .with_symmetry(Symmetry::Horizontal)
    }

    /// Sets the share of the map's inner tiles that become floor, mirror images included;
    /// values outside `0..=1` are clamped. The five-tile seed is always dug, so shares below
    /// it give just the seed. Digging also stops when walkers make no progress for a long
    /// time.
    ///
    /// # Panics
    ///
    /// Panics when `floor_share` is NaN.
    #[must_use]
    pub const fn with_floor_share(mut self, floor_share: f64) -> Self {
        assert!(!floor_share.is_nan(), "the floor share must be a number");
        self.floor_share = floor_share.clamp(0.0, 1.0);
        self
    }

    /// Sets the side of the square brush in tiles.
    ///
    /// # Panics
    ///
    /// Panics when `brush` is zero.
    #[must_use]
    pub const fn with_brush(mut self, brush: usize) -> Self {
        assert!(brush > 0, "the brush is at least one tile");
        self.brush = brush;
        self
    }

    /// Sets the mirroring of dug tiles.
    #[must_use]
    pub const fn with_symmetry(mut self, symmetry: Symmetry) -> Self {
        self.symmetry = symmetry;
        self
    }

    /// Generates a cave `width` × `height` tiles large.
    #[must_use]
    pub fn generate(&self, width: usize, height: usize) -> DungeonGrid {
        self.generate_with(width, height, &mut ())
    }

    /// Generates a cave and reports the kept floors in digging order, walls, the exit (the
    /// floor farthest from the centre) and completion to `visitor`.
    pub fn generate_with<V: DungeonGenerationVisitor>(
        &self,
        width: usize,
        height: usize,
        visitor: &mut V,
    ) -> DungeonGrid {
        let mut dungeon = DungeonGrid::new(width, height);
        let centre = GridCoord2D::new(width / 2, height / 2);
        let dug = if width >= 5 && height >= 5 {
            self.grow(&mut dungeon, centre)
        } else {
            Vec::new()
        };

        let exit = keep_reachable(&mut dungeon, centre, &dug, visitor);
        finish(&mut dungeon, exit, visitor);
        dungeon
    }

    /// Digs a plus-shaped seed around `centre`, then sends walkers until the floor share is
    /// dug or 50 walkers in a row add nothing. Returns the dug tiles in order.
    fn grow(&self, dungeon: &mut DungeonGrid, centre: GridCoord2D) -> Vec<GridCoord2D> {
        let mut rng = StdRng::seed_from_u64(self.seed);
        let target = share(
            self.floor_share,
            (dungeon.width() - 2) * (dungeon.height() - 2),
        );
        let mut dug = Vec::new();
        for (x, y) in [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)] {
            let coord = GridCoord2D::new(
                centre.x.saturating_add_signed(x),
                centre.y.saturating_add_signed(y),
            );
            paint(dungeon, coord, 1, self.symmetry, &mut dug);
        }

        let mut idle = 0;
        while dug.len() < target && idle < 50 {
            let before = dug.len();
            if let Some(at) = self.walk(dungeon, centre, &mut rng) {
                paint(dungeon, at, self.brush, self.symmetry, &mut dug);
            }

            idle = if dug.len() > before { 0 } else { idle + 1 };
        }

        dug
    }

    /// Moves one walker until it sticks and returns the tile to dig, or `None` when it
    /// wanders for too long.
    fn walk(
        &self,
        dungeon: &DungeonGrid,
        centre: GridCoord2D,
        rng: &mut StdRng,
    ) -> Option<GridCoord2D> {
        let (width, height) = (dungeon.width(), dungeon.height());
        let is_floor = |c: GridCoord2D| dungeon.get(c) == Some(TileType::Floor);
        let random_tile = |rng: &mut StdRng| {
            GridCoord2D::new(
                rng.random_range(1..width - 1),
                rng.random_range(1..height - 1),
            )
        };
        let mut at = match self.aggregation {
            Aggregation::WalkOutwards => centre,
            _ => random_tile(rng),
        };
        if self.aggregation != Aggregation::WalkOutwards && is_floor(at) {
            return None;
        }

        for _ in 0..width.saturating_mul(height).saturating_mul(4) {
            let next = match self.aggregation {
                Aggregation::CentralAttractor => towards(at, centre),
                _ => stagger(dungeon, at, rng),
            };
            match self.aggregation {
                Aggregation::WalkOutwards if !is_floor(next) => return Some(next),
                Aggregation::WalkInwards | Aggregation::CentralAttractor if is_floor(next) => {
                    return Some(at);
                }
                _ => at = next,
            }
        }

        None
    }
}

/// Returns `at` moved one tile towards `target` along the axis with the larger distance.
fn towards(at: GridCoord2D, target: GridCoord2D) -> GridCoord2D {
    let step = |from: usize, to: usize| if from < to { from + 1 } else { from - 1 };
    if at.x.abs_diff(target.x) >= at.y.abs_diff(target.y) && at.x != target.x {
        GridCoord2D::new(step(at.x, target.x), at.y)
    } else if at.y != target.y {
        GridCoord2D::new(at.x, step(at.y, target.y))
    } else {
        at
    }
}
