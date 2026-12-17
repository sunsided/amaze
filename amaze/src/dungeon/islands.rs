//! Islands in open water, stamped from random circles and rectangles.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use super::drunkard::share;
use super::{DungeonGenerationStep, DungeonGenerationVisitor, DungeonGrid, TileType};
use crate::collections::BTreeSet;
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use crate::grid_rect::GridRect;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

/// Shortest side of an island's box in tiles.
const MIN_SIDE: usize = 8;

/// Fewest tiles of water between the boxes of two islands.
const GAP: usize = 3;

/// Boxes that may fail to fit in a row before the map counts as full.
const MAX_FAILURES: usize = 100;

/// Positions tried for each box.
const POSITIONS: usize = 13;

/// An archipelago: land is floor, and everything else is water.
///
/// Boxes of random size are scattered over the map, apart from each other, until the land
/// budget is spent or no more fit. Each box is then filled with overlapping circles and a few
/// rectangles, one in five of which erases land instead and so bites bays into the coast. Only
/// the largest connected piece of land in each box stays, so a box holds one island.
///
/// Islands are not connected to each other. The exit is the tile farthest from the northern
/// tip of the largest island. Maps too small for an island of 8 × 8 tiles and a
/// one-tile ring of water are all water.
///
/// # Examples
///
/// ```
/// use amaze::dungeon::Islands;
///
/// let map = Islands::new(7).with_size(25).with_water(0.6).generate(100, 80);
/// assert!(map.floor_count() > 0);
/// assert!(map.floor_count() <= 100 * 80 * 4 / 10);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Islands {
    /// Seed of the random number generator.
    seed: u64,
    /// Mean side of an island's box in tiles, at least [`MIN_SIDE`].
    size: usize,
    /// Smallest share of the map that stays water, `0..=1`.
    water: f64,
}

impl Islands {
    /// Creates a generator of islands about 30 tiles wide that cover at most half the map.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            size: 30,
            water: 0.5,
        }
    }

    /// Sets the mean side of an island's box in tiles; values below 8 count as 8. Single
    /// islands deviate by up to 40 %, and more along one axis to vary their proportions.
    #[must_use]
    pub const fn with_size(mut self, size: usize) -> Self {
        self.size = if size < MIN_SIDE { MIN_SIDE } else { size };
        self
    }

    /// Sets the smallest share of the map that stays water, clamped to `0..=1`. The real share is higher, since
    /// islands do not fill their boxes. The first island is placed even when it exceeds the
    /// land budget, which only matters on maps with a budget below 64 tiles.
    ///
    /// # Panics
    ///
    /// Panics when `water` is NaN.
    #[must_use]
    pub fn with_water(mut self, water: f64) -> Self {
        assert!(!water.is_nan(), "the water share must be a number");
        self.water = water.clamp(0.0, 1.0);
        self
    }

    /// Generates a map `width` × `height` tiles large.
    #[must_use]
    pub fn generate(&self, width: usize, height: usize) -> DungeonGrid {
        self.generate_with(width, height, &mut ())
    }

    /// Generates a map and reports the water row by row, the land island by island, the exit
    /// and completion to `visitor`.
    pub fn generate_with<V: DungeonGenerationVisitor>(
        &self,
        width: usize,
        height: usize,
        visitor: &mut V,
    ) -> DungeonGrid {
        let mut rng = StdRng::seed_from_u64(self.seed);
        let mut map = DungeonGrid::new(width, height);
        let islands: Vec<Vec<GridCoord2D>> = self
            .layout(width, height, &mut rng)
            .into_iter()
            .map(|area| raise_island(&mut map, area, &mut rng))
            .collect();

        flood(&mut map, visitor);
        for &coord in islands.iter().flatten() {
            visitor.on_step(&DungeonGenerationStep::PlaceFloor { coord });
        }

        let largest = islands.iter().max_by_key(|island| island.len());
        if let Some(&coord) = largest.and_then(|island| island.last()) {
            map.set_exit(coord);
            visitor.on_step(&DungeonGenerationStep::SetExit { coord });
        }

        visitor.on_step(&DungeonGenerationStep::Complete);
        map
    }

    /// Scatters boxes inside a one-tile border, [`GAP`] tiles apart, until the land budget is
    /// spent or [`MAX_FAILURES`] boxes in a row find no place.
    fn layout(&self, width: usize, height: usize, rng: &mut StdRng) -> Vec<GridRect> {
        if width.min(height) < MIN_SIDE + 2 {
            return Vec::new();
        }

        let budget = share(1.0 - self.water, width * height);
        let cap = budget.isqrt().max(MIN_SIDE);
        let caps = (cap.min(width - 2), cap.min(height - 2));
        let mut taken = vec![false; width * height];
        let mut areas = Vec::new();
        let (mut land, mut failures) = (0, 0);
        while failures < MAX_FAILURES {
            let sides = self.sides(caps, rng);
            let fits = areas.is_empty() || land + sides.0 * sides.1 <= budget;
            let place = fits
                .then(|| find_place(&taken, (width, height), sides, rng))
                .flatten();
            let Some(area) = place else {
                failures += 1;
                continue;
            };

            for coord in area.coords() {
                taken[coord.y * width + coord.x] = true;
            }

            land += area.width * area.height;
            failures = 0;
            areas.push(area);
        }

        areas
    }

    /// Draws the width and height of a box, each from [`MIN_SIDE`] to its cap in `caps`.
    fn sides(&self, caps: (usize, usize), rng: &mut StdRng) -> (usize, usize) {
        let mean = self.size.min(caps.0.max(caps.1));
        let side = mean * rng.random_range(60..=140) / 100;
        let stretch = rng.random_range(100..=140);
        let other = if rng.random() {
            side * stretch / 100
        } else {
            side * 100 / stretch
        };

        (side.clamp(MIN_SIDE, caps.0), other.clamp(MIN_SIDE, caps.1))
    }
}

#[cfg(feature = "std")]
impl Default for Islands {
    fn default() -> Self {
        Self::new(rand::random())
    }
}

/// A circle or rectangle that adds or erases land.
#[derive(Debug, Clone, Copy)]
struct Stamp {
    /// Centre, relative to the box's top-left; an erasing stamp may lie outside the box.
    centre: (i64, i64),
    /// Tiles from the centre to the edge, across and down; equal for circles.
    reach: (i64, i64),
    /// Whether the stamp is a circle rather than a rectangle.
    round: bool,
    /// Whether the stamp adds land rather than erasing it.
    adds: bool,
}

impl Stamp {
    /// Draws a stamp for a box of `sides` with a reach of 2 to `max_reach` tiles: one in five
    /// erases, one in twenty is a rectangle. Adding stamps lie wholly inside the box.
    fn random(sides: (i64, i64), max_reach: i64, rng: &mut StdRng) -> Self {
        let adds = !rng.random_ratio(1, 5);
        let round = !rng.random_ratio(1, 20);
        let radius = rng.random_range(2..=max_reach);
        let reach = if round {
            (radius, radius)
        } else {
            (radius, rng.random_range(2..=max_reach))
        };
        let mut along = |side: i64, reach: i64| {
            if adds {
                rng.random_range(reach..side - reach)
            } else {
                rng.random_range(-reach..side + reach)
            }
        };

        Self {
            centre: (along(sides.0, reach.0), along(sides.1, reach.1)),
            reach,
            round,
            adds,
        }
    }

    /// Adds or erases the stamp's tiles in `map`, clipped to `area`.
    fn press(&self, map: &mut DungeonGrid, area: GridRect) {
        let tile = if self.adds {
            TileType::Floor
        } else {
            TileType::Empty
        };
        let (width, height) = (signed(area.width), signed(area.height));
        let (cx, cy) = self.centre;
        for y in (cy - self.reach.1).max(0)..=(cy + self.reach.1).min(height - 1) {
            for x in (cx - self.reach.0).max(0)..=(cx + self.reach.0).min(width - 1) {
                let (dx, dy) = (x - cx, y - cy);
                if !self.round || dx * dx + dy * dy <= self.reach.0 * self.reach.0 {
                    map.set(
                        GridCoord2D::new(area.left() + unsigned(x), area.top() + unsigned(y)),
                        tile,
                    );
                }
            }
        }
    }
}

/// Returns a free place for a box of `sides` on a map of `size` tiles, or `None` when every
/// random position is closer than [`GAP`] to a `taken` tile.
fn find_place(
    taken: &[bool],
    size: (usize, usize),
    sides: (usize, usize),
    rng: &mut StdRng,
) -> Option<GridRect> {
    (0..POSITIONS).find_map(|_| {
        let x = rng.random_range(1..size.0 - sides.0);
        let y = rng.random_range(1..size.1 - sides.1);
        let mut rows = y.saturating_sub(GAP)..(y + sides.1 + GAP).min(size.1);
        let columns = x.saturating_sub(GAP)..(x + sides.0 + GAP).min(size.0);
        let blocked = rows.any(|row| {
            taken[row * size.0 + columns.start..row * size.0 + columns.end].contains(&true)
        });

        (!blocked).then(|| GridRect::new(GridCoord2D::new(x, y), sides.0, sides.1))
    })
}

/// Stamps an island into `area` and returns its tiles, nearest to its northern tip first.
/// Empty in the rare case that the last stamps erase all land.
fn raise_island(map: &mut DungeonGrid, area: GridRect, rng: &mut StdRng) -> Vec<GridCoord2D> {
    let sides = (signed(area.width), signed(area.height));
    let max_reach = (sides.0.min(sides.1) / 6).clamp(2, 8);
    for _ in 0..15 + area.width * area.height / 45 {
        Stamp::random(sides, max_reach, rng).press(map, area);
    }

    keep_largest_region(map, area)
}

/// Erases all land in `area` but its largest connected region, which it returns in
/// breadth-first order.
fn keep_largest_region(map: &mut DungeonGrid, area: GridRect) -> Vec<GridCoord2D> {
    let mut rest: BTreeSet<(usize, usize)> = area
        .coords()
        .filter(|&coord| map.is_floor(coord))
        .map(|coord| (coord.y, coord.x))
        .collect();
    let mut largest = Vec::new();
    while let Some(&(y, x)) = rest.first() {
        let mut region = map.reachable_floors(GridCoord2D::new(x, y));
        for coord in &region {
            rest.remove(&(coord.y, coord.x));
        }

        if region.len() > largest.len() {
            core::mem::swap(&mut region, &mut largest);
        }

        for coord in region {
            map.set(coord, TileType::Empty);
        }
    }

    largest
}

/// Turns every empty tile into water and reports it, row by row.
fn flood<V: DungeonGenerationVisitor>(map: &mut DungeonGrid, visitor: &mut V) {
    for y in 0..map.height() {
        for x in 0..map.width() {
            let coord = GridCoord2D::new(x, y);
            if map.get(coord) == Some(TileType::Empty) {
                map.set(coord, TileType::Water);
                visitor.on_step(&DungeonGenerationStep::PlaceWater { coord });
            }
        }
    }
}

/// Converts a tile count to a signed offset.
fn signed(value: usize) -> i64 {
    i64::try_from(value).expect("map sides fit in i64")
}

/// Converts an offset clipped to its box back to a tile count.
fn unsigned(value: i64) -> usize {
    usize::try_from(value).expect("clipped to the box")
}
