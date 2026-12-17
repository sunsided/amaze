//! Branching cave and road networks grown as rapidly-exploring random trees (RRT) with
//! the [`sampling-planning`](https://sunsided.github.io/planning-and-search/crates/sampling-planning/)
//! crate and rasterised onto tiles.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use crate::city::{CityGrid, CityTile, RoadClass};
use crate::collections::HashMap;
use crate::dungeon::{DungeonGrid, TileType};
use crate::grid_coord_2d::GridCoord2D;
use alloc::rc::Rc;
use core::cell::RefCell;
use rand::SeedableRng;
use rand::rngs::StdRng;
use sampling_planning::trees::{Rrt, RrtConfig};
use sampling_planning::{
    Euclidean, GoalRegion, Problem, StraightLine, UniformBox, Validity, ValidityChecker,
};

/// A point of the continuous plane the tree grows in; tile `(x, y)` covers
/// `[x, x + 1) × [y, y + 1)`.
type Point = [f64; 2];

/// A tree grown by RRT from the middle of the map: every iteration draws a random point
/// and extends the nearest node one step towards it, which fills open space with
/// branches that fork evenly in every direction. The branches become cave tunnels
/// ([`RrtNetwork::generate`]) or roads ([`RrtNetwork::generate_roads`]); a branch is wider,
/// or its road class higher, the more of the tree hangs off it, so trunks read as main
/// tunnels or arterials and twigs as crawlways or alleys.
///
/// # Examples
///
/// ```
/// use amaze::rrt::RrtNetwork;
///
/// let caves = RrtNetwork::new(3).generate(60, 40);
/// assert!(caves.floor_count() > 300);
///
/// let roads = RrtNetwork::new(3).generate_roads(60, 40);
/// assert_eq!(roads.road_graph().nodes.is_empty(), false);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct RrtNetwork {
    /// Seed of the random number generator.
    seed: u64,
    /// Number of RRT iterations; rejected extensions count too.
    iterations: usize,
    /// Length of one extension in tiles.
    step: f64,
    /// Tiles the tree may not enter, row by row, or empty for none.
    blocked: Vec<bool>,
}

impl RrtNetwork {
    /// Creates a generator with 400 iterations and 3-tile steps that always grows the
    /// same tree for the same seed.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            iterations: 400,
            step: 3.0,
            blocked: Vec::new(),
        }
    }

    /// Sets the number of RRT iterations, which bounds the number of branches.
    #[must_use]
    pub const fn with_iterations(mut self, iterations: usize) -> Self {
        self.iterations = iterations;
        self
    }

    /// Sets the length of one extension in tiles; values below 1 count as 1.
    ///
    /// # Panics
    ///
    /// Panics when `step` is NaN.
    #[must_use]
    pub fn with_step(mut self, step: f64) -> Self {
        assert!(!step.is_nan(), "the step must be a number");
        self.step = step.max(1.0);
        self
    }

    /// Sets the tiles the tree must avoid, such as water, row by row. A mask whose length
    /// does not match the map is ignored; a blocked middle tile leaves the map empty.
    #[must_use]
    pub fn with_blocked(mut self, blocked: Vec<bool>) -> Self {
        self.blocked = blocked;
        self
    }

    /// Grows the tree on a map `width` × `height` tiles large and carves it as cave
    /// tunnels with walls around them. The exit marks the root, in the middle.
    #[must_use]
    pub fn generate(&self, width: usize, height: usize) -> DungeonGrid {
        let mut dungeon = DungeonGrid::new(width, height);
        let Some(tree) = self.grow(width, height) else {
            return dungeon;
        };

        for (index, &(from, to)) in tree.edges.iter().enumerate() {
            let radius = 0.4 + 0.3 * f64::from(tree.weights[index]).ln();
            for tile in stamp(from, to, radius.min(2.6), width, height, &|t| {
                self.is_open(t, width, height)
            }) {
                if self.is_open(tile, width, height) {
                    dungeon.set(tile, TileType::Floor);
                }
            }
        }

        dungeon.set_exit(tile_of(tree.root));
        dungeon.place_walls();

        dungeon
    }

    /// Grows the tree on a map `width` × `height` tiles large and draws it as one-tile
    /// roads: arterials where at least an eighth of the tree hangs off a branch, streets
    /// where at least eight nodes do, and alleys elsewhere.
    #[must_use]
    pub fn generate_roads(&self, width: usize, height: usize) -> CityGrid {
        let mut city = CityGrid::new(width, height);
        let Some(tree) = self.grow(width, height) else {
            return city;
        };

        let total = tree.weights.iter().copied().max().unwrap_or(1);
        let mut order: Vec<usize> = (0..tree.edges.len()).collect();
        // Draw minor roads first so that a crossing keeps the higher class.
        order.sort_by_key(|&index| tree.weights[index]);
        for index in order {
            let weight = tree.weights[index];
            let class = match weight {
                w if w * 8 >= total => RoadClass::Arterial,
                w if w >= 8 => RoadClass::Street,
                _ => RoadClass::Alley,
            };
            let (from, to) = tree.edges[index];
            for tile in stamp(from, to, 0.0, width, height, &|t| {
                self.is_open(t, width, height)
            }) {
                if self.is_open(tile, width, height) {
                    city.set(tile, CityTile::Road(class));
                }
            }
        }

        city
    }

    /// Runs RRT and returns its tree, or `None` when the map is empty or the root is
    /// blocked.
    fn grow(&self, width: usize, height: usize) -> Option<Tree> {
        if width == 0 || height == 0 {
            return None;
        }

        #[expect(clippy::cast_precision_loss, reason = "map sizes are far below 2^52")]
        let (w, h) = (width as f64, height as f64);
        let root = [w / 2.0, h / 2.0];
        let accepted = Rc::new(RefCell::new(Vec::new()));
        let checker = Recorder {
            free: |point: &Point| self.is_free(point, width, height),
            accepted: Rc::clone(&accepted),
        };
        let problem = Problem {
            space: Euclidean::<2>,
            sampler: UniformBox::new([0.0, 0.0], [w, h]),
            checker,
            steering: StraightLine::new(self.step),
            start: root,
            // A goal outside the map: the tree only explores.
            goal: GoalRegion::new([-1.0e9, -1.0e9], 0.0),
        };
        let mut planner = Rrt::new(problem, RrtConfig { goal_bias: 0.0 }).ok()?;
        planner.run(self.iterations, &mut StdRng::seed_from_u64(self.seed));
        drop(planner);

        let edges = Rc::try_unwrap(accepted).ok()?.into_inner();

        Some(Tree::new(root, edges))
    }

    /// Returns whether `point` lies on the map and off blocked tiles.
    fn is_free(&self, point: &Point, width: usize, height: usize) -> bool {
        #[expect(clippy::cast_precision_loss, reason = "map sizes are far below 2^52")]
        let inside = point[0] >= 0.0
            && point[1] >= 0.0
            && point[0] < width as f64
            && point[1] < height as f64;

        inside && self.is_open(tile_of(*point), width, height)
    }

    /// Returns whether `tile` is not blocked by the mask; every tile is open when the mask
    /// does not match the `width` × `height` map.
    fn is_open(&self, tile: GridCoord2D, width: usize, height: usize) -> bool {
        let matches = width.checked_mul(height) == Some(self.blocked.len());

        !matches || tile.x >= width || tile.y >= height || !self.blocked[tile.y * width + tile.x]
    }
}

/// The grown tree.
#[derive(Debug)]
struct Tree {
    /// Where the tree started.
    root: Point,
    /// Every branch as `(parent, child)`, in the order RRT added them.
    edges: Vec<(Point, Point)>,
    /// For each edge, the number of nodes at or below its child.
    weights: Vec<u32>,
}

impl Tree {
    /// Builds the tree from its edges and counts the nodes below each.
    fn new(root: Point, edges: Vec<(Point, Point)>) -> Self {
        let key = |p: Point| (p[0].to_bits(), p[1].to_bits());
        let mut node_of = HashMap::from([(key(root), 0_usize)]);
        let mut parents = Vec::with_capacity(edges.len());
        for (index, &(from, to)) in edges.iter().enumerate() {
            parents.push(node_of.get(&key(from)).copied().unwrap_or(0));
            node_of.insert(key(to), index + 1);
        }

        // Node i + 1 is the child of edge i; children come after their parents.
        let mut sizes = vec![1_u32; edges.len() + 1];
        for index in (0..edges.len()).rev() {
            sizes[parents[index]] += sizes[index + 1];
        }

        Self {
            root,
            weights: sizes[1..].to_vec(),
            edges,
        }
    }
}

/// A validity checker that records every motion it accepts. RRT adds exactly the
/// extensions whose motion checks as valid, so the record is the tree.
struct Recorder<F> {
    /// Returns whether a point is free.
    free: F,
    /// The accepted motions, in order.
    accepted: Rc<RefCell<Vec<(Point, Point)>>>,
}

impl<F: Fn(&Point) -> bool> ValidityChecker<Euclidean<2>> for Recorder<F> {
    fn check_state(&self, state: &Point) -> Validity {
        if (self.free)(state) {
            Validity::Valid
        } else {
            Validity::Invalid
        }
    }

    fn check_motion(&self, _: &Euclidean<2>, from: &Point, to: &Point) -> Validity {
        let open = |tile: GridCoord2D| (self.free)(&centre_of(tile));
        if !samples(*from, *to, 0.25).all(|point| (self.free)(&point)) || squeezes(*from, *to, open)
        {
            return Validity::Invalid;
        }

        self.accepted.borrow_mut().push((*from, *to));

        Validity::Valid
    }
}

/// Returns points along the segment from `a` to `b`, both included, at most `spacing`
/// apart.
fn samples(a: Point, b: Point, spacing: f64) -> impl Iterator<Item = Point> {
    let length = (b[0] - a[0]).hypot(b[1] - a[1]);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "short segments"
    )]
    let count = (length / spacing).ceil().max(1.0) as u32;

    (0..=count).map(move |i| {
        let t = f64::from(i) / f64::from(count);
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    })
}

/// Returns whether the segment from `a` to `b` steps diagonally between two blocked
/// corner tiles, where no 4-connected line of open tiles can follow it.
fn squeezes(a: Point, b: Point, open: impl Fn(GridCoord2D) -> bool) -> bool {
    let tiles: Vec<GridCoord2D> = samples(a, b, 0.25).map(tile_of).collect();

    tiles.windows(2).any(|step| {
        let (before, here) = (step[0], step[1]);
        before.x != here.x
            && before.y != here.y
            && !open(GridCoord2D::new(here.x, before.y))
            && !open(GridCoord2D::new(before.x, here.y))
    })
}

/// Returns the centre of `tile` as a point.
#[expect(clippy::cast_precision_loss, reason = "map sizes are far below 2^52")]
fn centre_of(tile: GridCoord2D) -> Point {
    [tile.x as f64 + 0.5, tile.y as f64 + 0.5]
}

/// Returns the tiles within `radius` of the segment from `a` to `b` that lie on the map,
/// always including a 4-connected line of tiles along it, so thin branches stay
/// connected. On a diagonal step the corner tile is the open one of the two, by `open`.
fn stamp(
    a: Point,
    b: Point,
    radius: f64,
    width: usize,
    height: usize,
    open: &dyn Fn(GridCoord2D) -> bool,
) -> Vec<GridCoord2D> {
    let mut tiles = Vec::new();
    let mut previous: Option<GridCoord2D> = None;
    for [x, y] in samples(a, b, 0.25) {
        let here = tile_of([x, y]);
        if let Some(before) = previous.filter(|b| b.x != here.x && b.y != here.y) {
            // A diagonal step: add a corner tile so the line stays 4-connected. The tree
            // rejects motions that squeeze between two blocked corners, so when one
            // corner is blocked the other is open.
            let corner = GridCoord2D::new(here.x, before.y);
            tiles.push(if open(corner) {
                corner
            } else {
                GridCoord2D::new(before.x, here.y)
            });
        }

        tiles.push(here);
        previous = Some(here);
        tiles.extend(disc([x, y], radius, width, height));
    }

    tiles.retain(|t| t.x < width && t.y < height);
    tiles.sort_unstable_by_key(|t| (t.y, t.x));
    tiles.dedup();

    tiles
}

/// Returns the tiles on the map whose offset from `centre` by whole tiles is within
/// `radius`.
fn disc(centre: Point, radius: f64, width: usize, height: usize) -> Vec<GridCoord2D> {
    let reach = radius.max(0.0).floor();
    let mut tiles = Vec::new();
    let mut dy = -reach;
    while dy <= reach {
        let mut dx = -reach;
        while dx <= reach {
            let (px, py) = (centre[0] + dx, centre[1] + dy);
            #[expect(clippy::cast_precision_loss, reason = "map sizes are far below 2^52")]
            let inside = px >= 0.0 && py >= 0.0 && px < width as f64 && py < height as f64;
            if inside && dx.hypot(dy) <= radius {
                tiles.push(tile_of([px, py]));
            }

            dx += 1.0;
        }

        dy += 1.0;
    }

    tiles
}

/// Returns the tile holding `point`, which must lie at non-negative coordinates.
fn tile_of(point: Point) -> GridCoord2D {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "points lie on the map"
    )]
    GridCoord2D::new(point[0] as usize, point[1] as usize)
}
