//! Voronoi hive dungeons: cells around random seeds, walled apart, joined by doors.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use super::drunkard::{finish, keep_reachable};
use super::{DungeonGenerationVisitor, DungeonGrid, TileType};
use crate::collections::BTreeMap;
use crate::generators::helpers::union_find::UnionFind;
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{RngExt, SeedableRng};

/// How the distance to a seed is measured; it shapes the cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Distance {
    /// Straight-line distance: convex, roundish cells.
    Euclidean,
    /// Sum of the axis distances: diamond-edged cells.
    Manhattan,
    /// Larger of the axis distances: square-edged cells.
    Chebyshev,
}

impl Distance {
    /// Returns the distance between two tiles, squared for [`Self::Euclidean`] (the order
    /// is what matters).
    const fn between(self, a: GridCoord2D, b: GridCoord2D) -> usize {
        let (dx, dy) = (a.x.abs_diff(b.x), a.y.abs_diff(b.y));
        match self {
            Self::Euclidean => dx * dx + dy * dy,
            Self::Manhattan => dx + dy,
            Self::Chebyshev => {
                if dx > dy {
                    dx
                } else {
                    dy
                }
            }
        }
    }
}

/// A Voronoi hive (Herbert Wolverson's roguelike tutorial): every tile belongs to its
/// nearest seed, a one-tile wall runs along each cell boundary, and doors join neighbouring
/// cells along a random spanning tree of the cell graph plus a share of extra doors for
/// loops. Floors the first cell cannot reach (slivers cut off by walls) are removed.
///
/// # Examples
///
/// ```
/// use amaze::dungeon::{Distance, VoronoiHive};
///
/// let dungeon = VoronoiHive::new(3).with_distance(Distance::Manhattan).generate(60, 40);
/// let exit = dungeon.exit().unwrap();
/// assert_eq!(dungeon.reachable_floors(exit).len(), dungeon.floor_count());
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoronoiHive {
    /// Seed of the random number generator.
    seed: u64,
    /// Number of cells.
    cells: usize,
    /// Distance metric.
    distance: Distance,
    /// Share of the non-tree neighbour pairs that get a door too, `0..=1`.
    loop_share: f64,
}

impl VoronoiHive {
    /// Creates a generator with 32 Euclidean cells and 20 % extra doors that always
    /// produces the same hive for the same seed.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            cells: 32,
            distance: Distance::Euclidean,
            loop_share: 0.2,
        }
    }

    /// Sets the number of cells.
    #[must_use]
    pub const fn with_cells(mut self, cells: usize) -> Self {
        self.cells = cells;
        self
    }

    /// Sets the distance metric.
    #[must_use]
    pub const fn with_distance(mut self, distance: Distance) -> Self {
        self.distance = distance;
        self
    }

    /// Sets the share of non-tree neighbour pairs that get a door; values outside `0..=1`
    /// are clamped.
    ///
    /// # Panics
    ///
    /// Panics when `loop_share` is NaN.
    #[must_use]
    pub const fn with_loop_share(mut self, loop_share: f64) -> Self {
        assert!(!loop_share.is_nan(), "the loop share must be a number");
        self.loop_share = loop_share.clamp(0.0, 1.0);
        self
    }

    /// Generates a hive `width` × `height` tiles large.
    #[must_use]
    pub fn generate(&self, width: usize, height: usize) -> DungeonGrid {
        self.generate_with(width, height, &mut ())
    }

    /// Generates a hive and reports the cell floors row by row, then the doors (also as
    /// [`PlaceFloor`](super::DungeonGenerationStep::PlaceFloor)), the walls, the exit and
    /// completion to `visitor`.
    pub fn generate_with<V: DungeonGenerationVisitor>(
        &self,
        width: usize,
        height: usize,
        visitor: &mut V,
    ) -> DungeonGrid {
        let mut dungeon = DungeonGrid::new(width, height);
        if width < 5 || height < 5 || self.cells == 0 {
            finish(&mut dungeon, None, visitor);
            return dungeon;
        }

        let mut rng = StdRng::seed_from_u64(self.seed);
        let seeds: Vec<GridCoord2D> = (0..self.cells)
            .map(|_| {
                GridCoord2D::new(
                    rng.random_range(1..width - 1),
                    rng.random_range(1..height - 1),
                )
            })
            .collect();
        let labels = self.label(width, height, &seeds);
        let mut dug = carve_cells(&mut dungeon, &labels);
        let (regions, count) = floor_regions(&dungeon, &dug);
        dug.extend(self.open_doors(&mut dungeon, &regions, count, &mut rng));

        let start = largest_region_start(&dungeon, &dug).unwrap_or(seeds[0]);
        let exit = keep_reachable(&mut dungeon, start, &dug, visitor);
        finish(&mut dungeon, exit, visitor);
        dungeon
    }

    /// Returns, row by row, the index of the nearest seed of every tile (the lowest on
    /// ties), or `None` on the map's border.
    fn label(&self, width: usize, height: usize, seeds: &[GridCoord2D]) -> Vec<Option<usize>> {
        (0..height)
            .flat_map(|y| (0..width).map(move |x| GridCoord2D::new(x, y)))
            .map(|tile| {
                let border =
                    tile.x == 0 || tile.y == 0 || tile.x + 1 == width || tile.y + 1 == height;
                (!border).then(|| {
                    (0..seeds.len()).min_by_key(|&s| (self.distance.between(tile, seeds[s]), s))
                })?
            })
            .collect()
    }

    /// Opens one door per neighbouring pair of floor regions along a random spanning tree,
    /// plus `loop_share` of the other pairs, and returns the door tiles.
    fn open_doors(
        &self,
        dungeon: &mut DungeonGrid,
        regions: &[Option<usize>],
        count: usize,
        rng: &mut StdRng,
    ) -> Vec<GridCoord2D> {
        let mut pairs: Vec<((usize, usize), GridCoord2D)> =
            door_sites(dungeon, regions).into_iter().collect();
        pairs.shuffle(rng);

        let mut sets = UnionFind::new(count);
        let mut doors = Vec::new();
        for ((a, b), door) in pairs {
            if sets.union(a, b) || rng.random_bool(self.loop_share) {
                dungeon.set(door, TileType::Floor);
                doors.push(door);
            }
        }

        doors
    }
}

#[cfg(feature = "std")]
impl Default for VoronoiHive {
    fn default() -> Self {
        Self::new(rand::random())
    }
}

/// Returns a floor of the largest connected group of `floors`, so slivers that walls cut
/// off are what gets removed.
fn largest_region_start(dungeon: &DungeonGrid, floors: &[GridCoord2D]) -> Option<GridCoord2D> {
    let mut seen = crate::collections::HashSet::new();
    let mut best: Option<(usize, GridCoord2D)> = None;
    for &floor in floors {
        if seen.contains(&floor) {
            continue;
        }

        let region = dungeon.reachable_floors(floor);
        if best.is_none_or(|(size, _)| region.len() > size) {
            best = Some((region.len(), floor));
        }
        seen.extend(region);
    }

    best.map(|(_, floor)| floor)
}

/// Returns, row by row, the connected floor region of every tile and the region count.
/// Regions rather than seeds get doors: ties can split a cell (notably with
/// [`Distance::Chebyshev`]), and every piece needs its own door.
fn floor_regions(dungeon: &DungeonGrid, floors: &[GridCoord2D]) -> (Vec<Option<usize>>, usize) {
    let width = dungeon.width();
    let mut regions = vec![None; width * dungeon.height()];
    let mut count = 0;
    for &floor in floors {
        if regions[floor.y * width + floor.x].is_some() {
            continue;
        }

        for tile in dungeon.reachable_floors(floor) {
            regions[tile.y * width + tile.x] = Some(count);
        }
        count += 1;
    }

    (regions, count)
}

/// Carves every tile whose left and upper neighbours belong to its own cell (or the
/// border), so a one-tile wall separates cells, and returns the floors row by row.
fn carve_cells(dungeon: &mut DungeonGrid, labels: &[Option<usize>]) -> Vec<GridCoord2D> {
    let width = dungeon.width();
    let mut dug = Vec::new();
    for (index, label) in labels.iter().enumerate() {
        let Some(label) = *label else {
            continue;
        };

        let differs = |other: usize| labels[other].is_some_and(|l| l != label);
        if !differs(index - 1) && !differs(index - width) {
            let coord = GridCoord2D::new(index % width, index / width);
            dungeon.set(coord, TileType::Floor);
            dug.push(coord);
        }
    }

    dug
}

/// Returns, for each pair of neighbouring regions, a wall tile that joins them when opened:
/// the middle one of the straight walls between them (floor of one cell on one side, of the
/// other on the opposite side), or, where the boundary only runs diagonally, the first wall
/// that touches floor of both. Ordered by pair, so seeding stays deterministic.
fn door_sites(
    dungeon: &DungeonGrid,
    labels: &[Option<usize>],
) -> BTreeMap<(usize, usize), GridCoord2D> {
    let width = dungeon.width();
    let mut straight: BTreeMap<(usize, usize), Vec<GridCoord2D>> = BTreeMap::new();
    let mut corner: BTreeMap<(usize, usize), GridCoord2D> = BTreeMap::new();
    let floor_label = |x: usize, y: usize| {
        let coord = GridCoord2D::new(x, y);
        (dungeon.get(coord) == Some(TileType::Floor))
            .then(|| labels[y * width + x])
            .flatten()
    };

    for y in 1..dungeon.height() - 1 {
        for x in 1..width - 1 {
            let wall = GridCoord2D::new(x, y);
            if dungeon.get(wall) == Some(TileType::Floor) {
                continue;
            }

            let [left, right, up, down] =
                [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)].map(|(x, y)| floor_label(x, y));
            for (a, b) in [(left, right), (up, down)] {
                if let (Some(a), Some(b)) = (a, b) {
                    if a != b {
                        straight.entry((a.min(b), a.max(b))).or_default().push(wall);
                    }
                }
            }

            let around: Vec<usize> = [left, up, right, down].into_iter().flatten().collect();
            for (i, &a) in around.iter().enumerate() {
                for &b in &around[i + 1..] {
                    if a != b {
                        corner.entry((a.min(b), a.max(b))).or_insert(wall);
                    }
                }
            }
        }
    }

    let mut sites = corner;
    for (pair, walls) in straight {
        sites.insert(pair, walls[walls.len() / 2]);
    }

    sites
}
