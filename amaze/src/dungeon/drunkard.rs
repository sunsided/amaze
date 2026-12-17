//! Drunkard's-walk caves with Wolverson's variants: spawn modes, brush size, symmetry.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use super::{DungeonGenerationStep, DungeonGenerationVisitor, DungeonGrid, TileType};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

/// Where each new walker starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spawn {
    /// Every walker starts in the middle of the map.
    Centre,
    /// The first walker starts in the middle, later ones on a random dug floor.
    RandomFloor,
}

/// Which mirror images of every dug tile are dug too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Symmetry {
    /// No mirroring.
    None,
    /// Mirror left to right.
    Horizontal,
    /// Mirror top to bottom.
    Vertical,
    /// Mirror both ways, four tiles per dug tile.
    Both,
}

/// Drunkard's-walk caves (Herbert Wolverson's roguelike tutorial): walkers stagger in
/// random edge directions for a set lifetime, digging a square brush and its mirror images,
/// until a share of the map is floor. Floors the start cannot reach (mirror images may
/// land apart) are removed.
///
/// The presets reproduce Wolverson's named variants.
///
/// # Examples
///
/// ```
/// use amaze::dungeon::DrunkardsWalk;
///
/// let dungeon = DrunkardsWalk::fearful_symmetry(4).generate(60, 40);
/// let exit = dungeon.exit().unwrap();
/// assert_eq!(dungeon.reachable_floors(exit).len(), dungeon.floor_count());
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrunkardsWalk {
    /// Seed of the random number generator.
    seed: u64,
    /// Where walkers start.
    spawn: Spawn,
    /// Steps each walker takes.
    lifetime: usize,
    /// Share of the map to dig, `0..=1`.
    floor_share: f64,
    /// Side of the square brush in tiles, at least 1.
    brush: usize,
    /// Mirroring of dug tiles.
    symmetry: Symmetry,
}

impl DrunkardsWalk {
    /// Creates the "open area" preset: walkers from the centre, 400 steps each, half the
    /// map dug with a one-tile brush.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            spawn: Spawn::Centre,
            lifetime: 400,
            floor_share: 0.5,
            brush: 1,
            symmetry: Symmetry::None,
        }
    }

    /// Creates the "open halls" preset: like [`new`](Self::new), but walkers after the
    /// first start on random floor.
    #[must_use]
    pub const fn open_halls(seed: u64) -> Self {
        Self::new(seed).with_spawn(Spawn::RandomFloor)
    }

    /// Creates the "winding passages" preset: walkers from random floor, 100 steps each,
    /// 40 % of the map dug.
    #[must_use]
    pub const fn winding_passages(seed: u64) -> Self {
        Self::open_halls(seed)
            .with_lifetime(100)
            .with_floor_share(0.4)
    }

    /// Creates the "fat passages" preset: winding passages with a two-tile brush.
    #[must_use]
    pub const fn fat_passages(seed: u64) -> Self {
        Self::winding_passages(seed).with_brush(2)
    }

    /// Creates the "fearful symmetry" preset: winding passages mirrored both ways.
    #[must_use]
    pub const fn fearful_symmetry(seed: u64) -> Self {
        Self::winding_passages(seed).with_symmetry(Symmetry::Both)
    }

    /// Sets where walkers start.
    #[must_use]
    pub const fn with_spawn(mut self, spawn: Spawn) -> Self {
        self.spawn = spawn;
        self
    }

    /// Sets the steps each walker takes.
    #[must_use]
    pub const fn with_lifetime(mut self, lifetime: usize) -> Self {
        self.lifetime = lifetime;
        self
    }

    /// Sets the share of the map's inner tiles that become floor, mirror images included;
    /// values outside `0..=1` are clamped. Digging also stops when the walkers make no
    /// progress for a long time.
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
    /// floor farthest from the start) and completion to `visitor`.
    pub fn generate_with<V: DungeonGenerationVisitor>(
        &self,
        width: usize,
        height: usize,
        visitor: &mut V,
    ) -> DungeonGrid {
        let mut dungeon = DungeonGrid::new(width, height);
        let start = GridCoord2D::new(width / 2, height / 2);
        let dug = if width >= 3 && height >= 3 {
            self.dig(&mut dungeon, start)
        } else {
            Vec::new()
        };

        let exit = keep_reachable(&mut dungeon, start, &dug, visitor);
        finish(&mut dungeon, exit, visitor);
        dungeon
    }

    /// Runs walkers until the floor share is dug or 50 walkers in a row add nothing, and
    /// returns the dug tiles in order.
    fn dig(&self, dungeon: &mut DungeonGrid, start: GridCoord2D) -> Vec<GridCoord2D> {
        let mut rng = StdRng::seed_from_u64(self.seed);
        let target = share(
            self.floor_share,
            (dungeon.width() - 2) * (dungeon.height() - 2),
        );
        let mut dug = Vec::new();
        let mut idle = 0;
        while dug.len() < target.max(1) && idle < 50 {
            let before = dug.len();
            let mut at = match self.spawn {
                Spawn::RandomFloor if !dug.is_empty() => dug[rng.random_range(0..dug.len())],
                _ => start,
            };

            for _ in 0..self.lifetime.max(1) {
                self.paint(dungeon, at, &mut dug);
                at = stagger(dungeon, at, &mut rng);
            }

            idle = if dug.len() > before { 0 } else { idle + 1 };
        }

        dug
    }

    /// Digs the brush at `at` and its mirror images, recording new floors in `dug`.
    fn paint(&self, dungeon: &mut DungeonGrid, at: GridCoord2D, dug: &mut Vec<GridCoord2D>) {
        paint(dungeon, at, self.brush, self.symmetry, dug);
    }
}

#[cfg(feature = "std")]
impl Default for DrunkardsWalk {
    fn default() -> Self {
        Self::new(rand::random())
    }
}

/// Digs a `brush` × `brush` square with its top-left at `at` and its mirror images under
/// `symmetry`, inside a one-tile border, recording new floors in `dug`.
pub(super) fn paint(
    dungeon: &mut DungeonGrid,
    at: GridCoord2D,
    brush: usize,
    symmetry: Symmetry,
    dug: &mut Vec<GridCoord2D>,
) {
    let (width, height) = (dungeon.width(), dungeon.height());
    for y in at.y..at.y.saturating_add(brush).min(height) {
        for x in at.x..at.x.saturating_add(brush).min(width) {
            for (mx, my) in mirrors(symmetry, x, y, width, height) {
                let coord = GridCoord2D::new(mx, my);
                let inside = mx >= 1 && my >= 1 && mx + 1 < width && my + 1 < height;
                if inside && dungeon.get(coord) != Some(TileType::Floor) {
                    dungeon.set(coord, TileType::Floor);
                    dug.push(coord);
                }
            }
        }
    }
}

/// Removes the `dug` floors that `start` cannot reach, reports the others in digging
/// order and returns the floor farthest from `start`, if any.
pub(super) fn keep_reachable<V: DungeonGenerationVisitor>(
    dungeon: &mut DungeonGrid,
    start: GridCoord2D,
    dug: &[GridCoord2D],
    visitor: &mut V,
) -> Option<GridCoord2D> {
    let kept = dungeon.reachable_floors(start);
    if kept.len() < dug.len() {
        let keep: crate::collections::HashSet<GridCoord2D> = kept.iter().copied().collect();
        dug.iter()
            .filter(|c| !keep.contains(*c))
            .for_each(|&c| dungeon.set(c, TileType::Empty));
    }

    for &coord in dug
        .iter()
        .filter(|&&c| dungeon.get(c) == Some(TileType::Floor))
    {
        visitor.on_step(&DungeonGenerationStep::PlaceFloor { coord });
    }

    kept.last().copied()
}

/// Returns `share` of `tiles`, rounded down.
pub(super) fn share(share: f64, tiles: usize) -> usize {
    #[expect(clippy::cast_precision_loss, reason = "tile counts are far below 2^52")]
    let tiles = tiles as f64;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "share is in 0..=1"
    )]
    let count = (share * tiles) as usize;

    count
}

/// Returns `at` moved one tile in a random edge direction, staying inside a one-tile border.
pub(super) fn stagger(dungeon: &DungeonGrid, at: GridCoord2D, rng: &mut StdRng) -> GridCoord2D {
    let (x, y) = match rng.random_range(0..4) {
        0 => (at.x.saturating_sub(1).max(1), at.y),
        1 => ((at.x + 1).min(dungeon.width() - 2), at.y),
        2 => (at.x, at.y.saturating_sub(1).max(1)),
        _ => (at.x, (at.y + 1).min(dungeon.height() - 2)),
    };

    GridCoord2D::new(x, y)
}

/// Returns `(x, y)` and its mirror images under `symmetry` in a `width` × `height` map.
fn mirrors(
    symmetry: Symmetry,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
) -> Vec<(usize, usize)> {
    let (mx, my) = (width.saturating_sub(1 + x), height.saturating_sub(1 + y));
    match symmetry {
        Symmetry::None => vec![(x, y)],
        Symmetry::Horizontal => vec![(x, y), (mx, y)],
        Symmetry::Vertical => vec![(x, y), (x, my)],
        Symmetry::Both => vec![(x, y), (mx, y), (x, my), (mx, my)],
    }
}

/// Places walls, reports them, sets the exit and reports completion.
pub(super) fn finish<V: DungeonGenerationVisitor>(
    dungeon: &mut DungeonGrid,
    exit: Option<GridCoord2D>,
    visitor: &mut V,
) {
    dungeon.place_walls8();
    for y in 0..dungeon.height() {
        for x in 0..dungeon.width() {
            let coord = GridCoord2D::new(x, y);
            if dungeon.get(coord) == Some(TileType::Wall) {
                visitor.on_step(&DungeonGenerationStep::PlaceWall { coord });
            }
        }
    }

    if let Some(exit) = exit {
        dungeon.set_exit(exit);
        visitor.on_step(&DungeonGenerationStep::SetExit { coord: exit });
    }

    visitor.on_step(&DungeonGenerationStep::Complete);
}
