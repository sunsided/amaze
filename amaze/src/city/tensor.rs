//! Street networks traced along the eigenvectors of a tensor field (Chen et al. 2008).

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

mod field;

use super::geometry::{Point, coordinate};
use super::{CityGrid, CityTile, RoadClass, SLOTS};
use crate::collections::VecDeque;
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D, line4};
use field::{Basis, TensorField};
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

/// Tensor-field streets (Chen et al., *Interactive Procedural Street Modeling*, 2008): grid
/// and radial basis fields at random places are blended into one tensor field. Streamlines
/// traced with RK4 along its major eigenvector become arterials, those along the minor
/// eigenvector (perpendicular) streets. A streamline stops at the map's edge, where the
/// field vanishes, or when it comes within the separation distance of another streamline of
/// its family; the families cross each other freely. Grids give parallel blocks, radial
/// centres give spokes and rings, and their blend bends one into the other.
///
/// Road tiles not joined to the largest network (rare dangling pieces) are removed, so the
/// result is connected.
///
/// # Examples
///
/// ```
/// use amaze::city::{RoadClass, TensorStreets};
///
/// let city = TensorStreets::new(3).generate(96, 64);
/// assert!(city.iter().any(|(_, tile)| tile.road() == Some(RoadClass::Arterial)));
/// assert!(city.iter().any(|(_, tile)| tile.road() == Some(RoadClass::Street)));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TensorStreets {
    /// Seed of the random number generator.
    seed: u64,
    /// Number of grid basis fields.
    grids: usize,
    /// Number of radial basis fields.
    radials: usize,
    /// Least distance in tiles between two arterials.
    major_spacing: f64,
    /// Least distance in tiles between two streets.
    minor_spacing: f64,
}

/// A streamline family: arterials along the major eigenvector, streets along the minor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Family {
    /// Along the major eigenvector.
    Major,
    /// Along the minor eigenvector.
    Minor,
}

impl TensorStreets {
    /// Creates a generator with two grid fields, one radial field, arterials at least 12
    /// tiles apart and streets at least 6, that always traces the same streets for the
    /// same seed.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            grids: 2,
            radials: 1,
            major_spacing: 12.0,
            minor_spacing: 6.0,
        }
    }

    /// Sets the number of grid and radial basis fields; with none at all, one grid is used.
    #[must_use]
    pub const fn with_bases(mut self, grids: usize, radials: usize) -> Self {
        self.grids = grids;
        self.radials = radials;
        self
    }

    /// Sets the least distances in tiles between two arterials and between two streets.
    ///
    /// # Panics
    ///
    /// Panics unless both spacings are finite and at least 2.
    #[must_use]
    pub fn with_spacing(mut self, major: f64, minor: f64) -> Self {
        assert!(
            major.is_finite() && minor.is_finite(),
            "the spacings must be finite"
        );
        assert!(
            major >= 2.0 && minor >= 2.0,
            "streets are at least 2 tiles apart"
        );
        self.major_spacing = major;
        self.minor_spacing = minor;
        self
    }

    /// Traces streets on a map `width` × `height` tiles large.
    #[must_use]
    pub fn generate(&self, width: usize, height: usize) -> CityGrid {
        let mut city = CityGrid::new(width, height);
        if width < 5 || height < 5 {
            return city;
        }

        let mut rng = StdRng::seed_from_u64(self.seed);
        let field = self.field(width, height, &mut rng);
        let mut tracer = Tracer::new(&field, width, height);
        for attempt in 0..(width * height / 8).max(16) {
            let family = if attempt % 2 == 0 {
                Family::Major
            } else {
                Family::Minor
            };
            let spacing = self.spacing(family);
            let seed = Point::new(
                rng.random_range(1.0..coordinate(width - 2)),
                rng.random_range(1.0..coordinate(height - 2)),
            );
            let line = tracer.trace(seed, family, spacing);
            draw(&mut city, &line, family);
        }

        keep_largest_network(&mut city);
        city
    }

    /// Returns the separation distance of `family`.
    const fn spacing(&self, family: Family) -> f64 {
        match family {
            Family::Major => self.major_spacing,
            Family::Minor => self.minor_spacing,
        }
    }

    /// Places the basis fields at random and blends them.
    fn field(&self, width: usize, height: usize, rng: &mut StdRng) -> TensorField {
        let random_point = |rng: &mut StdRng| {
            Point::new(
                rng.random_range(0.0..coordinate(width)),
                rng.random_range(0.0..coordinate(height)),
            )
        };
        let mut bases: Vec<Basis> = (0..self.radials)
            .map(|_| Basis::Radial {
                centre: random_point(rng),
            })
            .collect();
        for _ in 0..self.grids.max(usize::from(self.radials == 0)) {
            let centre = random_point(rng);
            bases.push(Basis::Grid {
                centre,
                angle: rng.random_range(0.0..core::f64::consts::PI),
            });
        }

        TensorField::new(bases, coordinate(width.max(height)) / 2.5)
    }
}

#[cfg(feature = "std")]
impl Default for TensorStreets {
    fn default() -> Self {
        Self::new(rand::random())
    }
}

/// Traces streamlines and remembers which tiles each family's lines cover.
struct Tracer<'f> {
    /// The field to follow.
    field: &'f TensorField,
    /// Map width in tiles.
    width: usize,
    /// Map height in tiles.
    height: usize,
    /// For each family, the id of the line covering each tile, row by row.
    owners: [Vec<Option<usize>>; 2],
    /// Id of the next line.
    next_id: usize,
}

impl<'f> Tracer<'f> {
    /// Creates a tracer over a `width` × `height` map.
    fn new(field: &'f TensorField, width: usize, height: usize) -> Self {
        Self {
            field,
            width,
            height,
            owners: [vec![None; width * height], vec![None; width * height]],
            next_id: 0,
        }
    }

    /// Traces a streamline of `family` through `seed` both ways and returns its points in
    /// order, claiming their tiles; returns nothing, and claims nothing, when the seed is too
    /// close to a line of its family or the line is shorter than [`MIN_POINTS`].
    fn trace(&mut self, seed: Point, family: Family, spacing: f64) -> Vec<Point> {
        let id = self.next_id;
        self.next_id += 1;
        if self.crowded(seed, family, spacing, id) {
            return Vec::new();
        }

        let mut line: VecDeque<Point> = VecDeque::from([seed]);
        for backwards in [false, true] {
            let first = self.field.direction(seed, family == Family::Minor);
            let mut heading = first.map(|(x, y)| if backwards { (-x, -y) } else { (x, y) });
            let mut at = seed;
            for _ in 0..4 * (self.width + self.height) {
                let Some(next) = heading.and_then(|h| self.step(at, h, family)) else {
                    break;
                };
                if !self.inside(next.0) || self.crowded(next.0, family, spacing, id) {
                    break;
                }

                (at, heading) = (next.0, Some(next.1));
                if backwards {
                    line.push_front(at);
                } else {
                    line.push_back(at);
                }
            }
        }

        if line.len() < MIN_POINTS {
            return Vec::new();
        }

        for &point in &line {
            self.claim(point, family, id);
        }

        line.into()
    }

    /// Takes one RK4 step of one tile from `at`, keeping the eigenvector's sign aligned with
    /// `heading`; returns the new point and heading.
    fn step(&self, at: Point, heading: (f64, f64), family: Family) -> Option<(Point, (f64, f64))> {
        let direction = |p: Point| {
            let (x, y) = self.field.direction(p, family == Family::Minor)?;
            Some(if x * heading.0 + y * heading.1 < 0.0 {
                (-x, -y)
            } else {
                (x, y)
            })
        };
        let offset = |d: (f64, f64), h: f64| Point::new(d.0.mul_add(h, at.x), d.1.mul_add(h, at.y));

        let k1 = direction(at)?;
        let k2 = direction(offset(k1, 0.5))?;
        let k3 = direction(offset(k2, 0.5))?;
        let k4 = direction(offset(k3, 1.0))?;
        let (x, y) = (
            (k1.0 + 2.0 * k2.0 + 2.0 * k3.0 + k4.0) / 6.0,
            (k1.1 + 2.0 * k2.1 + 2.0 * k3.1 + k4.1) / 6.0,
        );
        let length = x.hypot(y);

        (length > 1e-9).then(|| {
            (
                Point::new(at.x + x / length, at.y + y / length),
                (x / length, y / length),
            )
        })
    }

    /// Returns whether `point` lies inside the map's one-tile border.
    fn inside(&self, point: Point) -> bool {
        point.x >= 1.0
            && point.y >= 1.0
            && point.x <= coordinate(self.width - 2)
            && point.y <= coordinate(self.height - 2)
    }

    /// Returns whether a line of `family` other than `id` covers a tile within `spacing`
    /// of `point`.
    fn crowded(&self, point: Point, family: Family, spacing: f64, id: usize) -> bool {
        let Some(centre) = point.tile(self.width, self.height) else {
            return true;
        };

        let reach = to_reach(spacing);
        let owners = &self.owners[family as usize];
        let ys = centre.y.saturating_sub(reach)..=(centre.y + reach).min(self.height - 1);
        ys.flat_map(|y| {
            (centre.x.saturating_sub(reach)..=(centre.x + reach).min(self.width - 1))
                .map(move |x| (x, y))
        })
        .filter(|&(x, y)| Point::of_tile(GridCoord2D::new(x, y)).distance(point) <= spacing)
        .any(|(x, y)| owners[y * self.width + x].is_some_and(|owner| owner != id))
    }

    /// Marks the tile under `point` as covered by line `id` of `family`.
    fn claim(&mut self, point: Point, family: Family, id: usize) {
        if let Some(tile) = point.tile(self.width, self.height) {
            self.owners[family as usize][tile.y * self.width + tile.x] = Some(id);
        }
    }
}

/// Streamlines with fewer points are dropped as stubs.
const MIN_POINTS: usize = 6;

/// Rasterises `line` as 4-connected road of `family`'s class; arterials win over streets.
fn draw(city: &mut CityGrid, line: &[Point], family: Family) {
    let class = match family {
        Family::Major => RoadClass::Arterial,
        Family::Minor => RoadClass::Street,
    };

    let (width, height) = (city.width(), city.height());
    let tiles: Vec<GridCoord2D> = line.iter().filter_map(|p| p.tile(width, height)).collect();
    for pair in tiles.windows(2) {
        for tile in line4(pair[0], pair[1]) {
            let wider = city
                .get(tile)
                .and_then(CityTile::road)
                .map_or(class, |old| old.min(class));
            city.set(tile, CityTile::Road(wider));
        }
    }
}

/// Removes road tiles outside the largest 4-connected road network.
fn keep_largest_network(city: &mut CityGrid) {
    let width = city.width();
    let mut group = vec![usize::MAX; width * city.height()];
    let mut sizes = Vec::new();
    let roads: Vec<GridCoord2D> = city
        .iter()
        .filter(|(_, t)| t.road().is_some())
        .map(|(c, _)| c)
        .collect();
    for &start in &roads {
        if group[start.y * width + start.x] != usize::MAX {
            continue;
        }

        let id = sizes.len();
        let mut size = 0;
        let mut queue = VecDeque::from([start]);
        group[start.y * width + start.x] = id;
        while let Some(at) = queue.pop_front() {
            size += 1;
            for next in (0..SLOTS).filter_map(|slot| city.neighbour(at, slot)) {
                let index = next.y * width + next.x;
                if group[index] == usize::MAX && city.get(next).and_then(CityTile::road).is_some() {
                    group[index] = id;
                    queue.push_back(next);
                }
            }
        }

        sizes.push(size);
    }

    let Some(largest) = (0..sizes.len()).max_by_key(|&id| (sizes[id], core::cmp::Reverse(id)))
    else {
        return;
    };

    for tile in roads
        .into_iter()
        .filter(|t| group[t.y * width + t.x] != largest)
    {
        city.set(tile, CityTile::Empty);
    }
}

/// Returns how many tiles `spacing` reaches, rounded up.
fn to_reach(spacing: f64) -> usize {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "spacings are checked to be finite and at least 2"
    )]
    let reach = spacing.ceil() as usize;

    reach
}
