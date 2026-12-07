//! Space colonization: branching networks grown towards scattered attractor points.

#[cfg(test)]
mod tests;

mod tree;

use super::drunkard::{finish, keep_reachable};
use super::{DungeonGenerationVisitor, DungeonGrid, TileType};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use crate::noise::Noise;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use tree::{Point, Tree};

/// Where the attractors of a [`SpaceColonization`] are scattered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attractors {
    /// Evenly over the map: a bushy network that fills it.
    Uniform,
    /// Weighted by Perlin noise: branches crowd into a few regions and leave others bare.
    Noise,
}

/// Space colonization (Runions et al., 2007): a tree grows from the bottom centre of the
/// map. Each step, every attractor pulls the node nearest to it (within an influence
/// radius); every pulled node grows a new node one step along the mean pull; attractors
/// within the kill radius of a node are consumed. Growth stops when the attractors are
/// gone or nothing grows. The tree is then drawn with a brush that is widest at the trunk
/// and thins towards the tips, like a river delta or a root cave.
///
/// # Examples
///
/// ```
/// use amaze::dungeon::{Attractors, SpaceColonization};
///
/// let dungeon = SpaceColonization::new(3).with_attractors(Attractors::Noise).generate(60, 40);
/// let exit = dungeon.exit().unwrap();
/// assert_eq!(dungeon.reachable_floors(exit).len(), dungeon.floor_count());
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpaceColonization {
    /// Seed of the random number generator.
    seed: u64,
    /// Number of attractors.
    count: usize,
    /// Where the attractors are scattered.
    attractors: Attractors,
    /// Distance in tiles within which an attractor pulls a node.
    influence: f64,
    /// Distance in tiles within which a node consumes an attractor.
    kill: f64,
    /// Brush radius in tiles at the trunk; tips are drawn one tile wide.
    trunk: usize,
}

impl SpaceColonization {
    /// Creates a generator with 300 uniform attractors, influence radius 10, kill radius 3
    /// and a trunk brush of radius 2, that always grows the same network for the same seed.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            count: 300,
            attractors: Attractors::Uniform,
            influence: 10.0,
            kill: 3.0,
            trunk: 2,
        }
    }

    /// Sets the number of attractors.
    #[must_use]
    pub const fn with_count(mut self, count: usize) -> Self {
        self.count = count;
        self
    }

    /// Sets where the attractors are scattered.
    #[must_use]
    pub const fn with_attractors(mut self, attractors: Attractors) -> Self {
        self.attractors = attractors;
        self
    }

    /// Sets the influence and kill radii in tiles; the kill radius is clamped to at least
    /// one tile and at most the influence radius.
    ///
    /// # Panics
    ///
    /// Panics unless `influence` is finite and at least 1, or when `kill` is NaN.
    #[must_use]
    pub fn with_radii(mut self, influence: f64, kill: f64) -> Self {
        assert!(
            influence.is_finite() && influence >= 1.0,
            "the influence radius must be at least 1"
        );
        assert!(!kill.is_nan(), "the kill radius must be a number");
        self.influence = influence;
        self.kill = kill.clamp(1.0, influence);
        self
    }

    /// Sets the brush radius in tiles at the trunk.
    #[must_use]
    pub const fn with_trunk(mut self, trunk: usize) -> Self {
        self.trunk = trunk;
        self
    }

    /// Generates a network `width` × `height` tiles large.
    #[must_use]
    pub fn generate(&self, width: usize, height: usize) -> DungeonGrid {
        self.generate_with(width, height, &mut ())
    }

    /// Generates a network and reports the floors in growth order, walls, the exit (the
    /// floor farthest from the root) and completion to `visitor`.
    pub fn generate_with<V: DungeonGenerationVisitor>(
        &self,
        width: usize,
        height: usize,
        visitor: &mut V,
    ) -> DungeonGrid {
        let mut dungeon = DungeonGrid::new(width, height);
        if width < 5 || height < 5 {
            finish(&mut dungeon, None, visitor);
            return dungeon;
        }

        let mut rng = StdRng::seed_from_u64(self.seed);
        let attractors = self.scatter(width, height, &mut rng);
        let root = Point::new(coordinate(width / 2), coordinate(height - 2));
        let tree = Tree::grow(root, attractors, self.influence, self.kill);
        let dug = self.draw(&mut dungeon, &tree);

        let exit = dug
            .first()
            .and_then(|&start| keep_reachable(&mut dungeon, start, &dug, visitor));
        finish(&mut dungeon, exit, visitor);
        dungeon
    }

    /// Returns up to `count` attractors inside the map's one-tile border; noise-weighted
    /// scattering gives up after `20 × count` tries, so sparse fields may yield fewer.
    fn scatter(&self, width: usize, height: usize, rng: &mut StdRng) -> Vec<Point> {
        let noise = Noise::new(self.seed);
        let (right, bottom) = (coordinate(width - 2), coordinate(height - 2));
        let mut points = Vec::with_capacity(self.count);
        for _ in 0..self.count.saturating_mul(20) {
            if points.len() == self.count {
                break;
            }

            let point = Point::new(rng.random_range(1.0..right), rng.random_range(1.0..bottom));
            let keep = match self.attractors {
                Attractors::Uniform => true,
                Attractors::Noise => {
                    let density = noise.fractal(point.x * 0.06, point.y * 0.06, 2, Noise::perlin);
                    rng.random_bool(density.mul_add(1.5, 0.25).clamp(0.0, 1.0))
                }
            };

            if keep {
                points.push(point);
            }
        }

        points
    }

    /// Draws every branch of `tree` in growth order, with a brush that shrinks from
    /// `trunk` at the root to zero at the tips, and returns the new floors in that order.
    fn draw(&self, dungeon: &mut DungeonGrid, tree: &Tree) -> Vec<GridCoord2D> {
        let leaves = tree.leaf_counts();
        let total = coordinate(leaves[0]);
        let mut dug = Vec::new();
        for (node, &below) in leaves.iter().enumerate() {
            let from = tree.parent(node).unwrap_or(node);
            let share = (coordinate(below) / total).sqrt();
            let radius = (coordinate(self.trunk) * share).round();
            for tile in line4(tile(dungeon, tree.at(from)), tile(dungeon, tree.at(node))) {
                brush(dungeon, tile, to_index(radius), &mut dug);
            }
        }

        dug
    }
}

impl Default for SpaceColonization {
    fn default() -> Self {
        Self::new(rand::random())
    }
}

/// Digs a disc of `radius` around `centre`, inside the map's one-tile border, recording
/// new floors in `dug`.
fn brush(
    dungeon: &mut DungeonGrid,
    centre: GridCoord2D,
    radius: usize,
    dug: &mut Vec<GridCoord2D>,
) {
    let (width, height) = (dungeon.width(), dungeon.height());
    let ys = centre.y.saturating_sub(radius).max(1)..=(centre.y + radius).min(height - 2);
    for y in ys {
        let xs = centre.x.saturating_sub(radius).max(1)..=(centre.x + radius).min(width - 2);
        for x in xs {
            let (dx, dy) = (x.abs_diff(centre.x), y.abs_diff(centre.y));
            let coord = GridCoord2D::new(x, y);
            if dx * dx + dy * dy <= radius * radius && dungeon.get(coord) != Some(TileType::Floor) {
                dungeon.set(coord, TileType::Floor);
                dug.push(coord);
            }
        }
    }
}

/// Returns the tiles of a 4-connected line from `a` to `b`, both included: every step
/// moves along one axis, so the line never leaks through a diagonal.
fn line4(a: GridCoord2D, b: GridCoord2D) -> Vec<GridCoord2D> {
    let (dx, dy) = (a.x.abs_diff(b.x), a.y.abs_diff(b.y));
    let mut at = a;
    let mut tiles = vec![a];
    let (mut moved_x, mut moved_y) = (0, 0);
    while at != b {
        // Step along the axis that lags behind the ideal line.
        if moved_x * dy <= moved_y * dx && at.x != b.x {
            at.x = if b.x > at.x { at.x + 1 } else { at.x - 1 };
            moved_x += 1;
        } else {
            at.y = if b.y > at.y { at.y + 1 } else { at.y - 1 };
            moved_y += 1;
        }

        tiles.push(at);
    }

    tiles
}

/// Returns the tile under `point`, clamped inside the map's one-tile border.
fn tile(dungeon: &DungeonGrid, point: Point) -> GridCoord2D {
    let clamp = |v: f64, size: usize| to_index(v.round()).clamp(1, size - 2);

    GridCoord2D::new(
        clamp(point.x, dungeon.width()),
        clamp(point.y, dungeon.height()),
    )
}

/// Converts a tile index or count to a coordinate.
fn coordinate(value: usize) -> f64 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "map sizes and counts are far below 2^52"
    )]
    let value = value as f64;

    value
}

/// Converts a rounded, non-negative coordinate to a tile index; negative values give 0.
fn to_index(value: f64) -> usize {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the value is rounded, and negative values saturate to 0 as intended"
    )]
    let index = value as usize;

    index
}
