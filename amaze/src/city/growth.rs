//! Agent-based road growth after Parish and Müller: proposed road segments are checked
//! against the network built so far, and accepted ones propose more.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use super::geometry::{Point, Segment, coordinate};
use super::{CityGrid, CityTile, RoadClass};
use crate::collections::BinaryHeap;
use crate::grid_coord_2d::line4;
use crate::noise::Noise;
use core::cmp::Reverse;
use core::f64::consts::{FRAC_PI_2, PI, TAU};
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

/// Delay before a street proposed by a highway is considered, so highways grow first.
const STREET_DELAY: u32 = 6;

/// Road growth after Parish and Müller (2001), simplified: a priority queue holds proposed
/// segments by delay. Each popped segment meets *local constraints*: it is dropped when it
/// leaves the map, cut short where it crosses an existing road, or snapped onto a nearby
/// road end. Accepted segments that were neither cut nor snapped propose more by *global
/// goals*: highways continue towards the densest of a few headings and branch now and then;
/// streets branch off sideways and continue while the population density, a Perlin field,
/// is high enough. Streets wait a while in the queue, so highways grow first.
///
/// Every segment starts on the network, and cut or snapped ends land on a road tile, so
/// the rasterised network is connected.
///
/// # Examples
///
/// ```
/// use amaze::city::{RoadClass, RoadGrowth};
///
/// let city = RoadGrowth::new(2).generate(96, 64);
/// assert!(city.iter().any(|(_, tile)| tile.road() == Some(RoadClass::Highway)));
/// assert!(city.road_graph().edges.len() > 30);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoadGrowth {
    /// Seed of the random number generator and the density field.
    seed: u64,
    /// Number of segments to accept before growth stops.
    segments: usize,
    /// Length of a highway segment in tiles.
    highway_length: f64,
    /// Length of a street segment in tiles.
    street_length: f64,
    /// Chance per side and segment that a street branches off.
    branch_chance: f64,
    /// Distance in tiles within which a segment end snaps to an existing road end.
    snap: f64,
}

impl RoadGrowth {
    /// Creates a generator with 500 segments, highway segments of 8 tiles, street segments
    /// of 5, a 40 % branch chance and a snap distance of 2.5 tiles, that always grows the
    /// same network for the same seed.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            segments: 500,
            highway_length: 8.0,
            street_length: 5.0,
            branch_chance: 0.4,
            snap: 2.5,
        }
    }

    /// Sets the number of segments to accept.
    #[must_use]
    pub const fn with_segments(mut self, segments: usize) -> Self {
        self.segments = segments;
        self
    }

    /// Sets the segment lengths of highways and streets in tiles.
    ///
    /// # Panics
    ///
    /// Panics unless both lengths are finite and at least 2.
    #[must_use]
    pub fn with_lengths(mut self, highway: f64, street: f64) -> Self {
        assert!(
            highway.is_finite() && street.is_finite(),
            "the lengths must be finite"
        );
        assert!(
            highway >= 2.0 && street >= 2.0,
            "segments are at least 2 tiles long"
        );
        self.highway_length = highway;
        self.street_length = street;
        self
    }

    /// Sets the chance per side and segment that a street branches off; clamped to
    /// `0..=1`.
    ///
    /// # Panics
    ///
    /// Panics when `branch_chance` is NaN.
    #[must_use]
    pub const fn with_branch_chance(mut self, branch_chance: f64) -> Self {
        assert!(
            !branch_chance.is_nan(),
            "the branch chance must be a number"
        );
        self.branch_chance = branch_chance.clamp(0.0, 1.0);
        self
    }

    /// Grows a road network on a map `width` × `height` tiles large.
    #[must_use]
    pub fn generate(&self, width: usize, height: usize) -> CityGrid {
        let mut city = CityGrid::new(width, height);
        if width < 5 || height < 5 {
            return city;
        }

        let roads = self.grow(width, height);
        draw(&mut city, &roads);
        city
    }

    /// Runs the proposal queue and returns the accepted segments.
    fn grow(&self, width: usize, height: usize) -> Vec<Segment> {
        let mut rng = StdRng::seed_from_u64(self.seed);
        let density = Density::new(self.seed, width, height);
        let mut queue = Queue::default();
        let centre = Point::new(coordinate(width / 2), coordinate(height / 2));
        let heading = rng.random_range(0.0..TAU);
        for angle in [heading, heading + PI] {
            queue.push(0, self.segment(centre, angle, true));
        }

        let mut roads: Vec<Segment> = Vec::new();
        while roads.len() < self.segments {
            let Some((delay, proposal)) = queue.pop() else {
                break;
            };
            let Some((segment, open)) = self.constrain(proposal, &roads, width, height) else {
                continue;
            };

            roads.push(segment);
            if open {
                for (wait, next) in self.propose(&segment, &density, &mut rng) {
                    queue.push(delay + wait, next);
                }
            }
        }

        roads
    }

    /// Applies the local constraints to `segment`: returns `None` when it leaves the map
    /// or is too short, otherwise the segment (cut at the first crossing or snapped to a
    /// nearby road end) and whether it may propose more.
    fn constrain(
        &self,
        mut segment: Segment,
        roads: &[Segment],
        width: usize,
        height: usize,
    ) -> Option<(Segment, bool)> {
        let inside = |p: Point| {
            p.x >= 1.0
                && p.y >= 1.0
                && p.x <= coordinate(width - 2)
                && p.y <= coordinate(height - 2)
        };
        if !inside(segment.b) {
            return None;
        }

        let mut open = true;
        if let Some(end) = first_crossing(&segment, roads, width, height) {
            segment.b = end;
            open = false;
        } else if let Some(end) = roads
            .iter()
            .flat_map(|road| [road.a, road.b])
            .filter(|&end| end.distance(segment.b) < self.snap && end.distance(segment.a) > 1e-6)
            .min_by(|p, q| p.distance(segment.b).total_cmp(&q.distance(segment.b)))
        {
            segment.b = end;
            open = false;
        }

        let duplicate = roads.iter().any(|road| {
            (road.a.distance(segment.a) < 0.5 && road.b.distance(segment.b) < 0.5)
                || (road.a.distance(segment.b) < 0.5 && road.b.distance(segment.a) < 0.5)
        });

        (segment.length() >= 1.0 && !duplicate).then_some((segment, open))
    }

    /// Returns the segments `segment` proposes by the global goals, with their delays.
    fn propose(
        &self,
        segment: &Segment,
        density: &Density,
        rng: &mut StdRng,
    ) -> Vec<(u32, Segment)> {
        let (end, angle) = (segment.b, segment.angle());
        let mut proposals = Vec::new();
        if segment.highway {
            let ahead = (-3..=3)
                .map(|step| angle + f64::from(step) * 0.08)
                .map(|heading| {
                    (
                        density.at(end.towards(heading, self.highway_length)),
                        heading,
                    )
                })
                .max_by(|p, q| p.0.total_cmp(&q.0))
                .map_or(angle, |(_, heading)| heading);
            proposals.push((1, self.segment(end, ahead, true)));
        } else if density.at(end) > 0.15 {
            proposals.push((
                1,
                self.segment(end, angle + rng.random_range(-0.05..0.05), false),
            ));
        }

        for side in [-FRAC_PI_2, FRAC_PI_2] {
            if segment.highway && rng.random_bool(0.04) {
                proposals.push((1, self.segment(end, angle + side, true)));
            } else if rng.random_bool((self.branch_chance * (0.5 + density.at(end))).min(1.0)) {
                let wait = if segment.highway { STREET_DELAY } else { 1 };
                proposals.push((wait, self.segment(end, angle + side, false)));
            }
        }

        proposals
    }

    /// Returns a highway or street segment from `from` heading `angle`.
    fn segment(&self, from: Point, angle: f64, highway: bool) -> Segment {
        let length = if highway {
            self.highway_length
        } else {
            self.street_length
        };

        Segment {
            a: from,
            b: from.towards(angle, length),
            highway,
        }
    }
}

#[cfg(feature = "std")]
impl Default for RoadGrowth {
    fn default() -> Self {
        Self::new(rand::random())
    }
}

/// Returns where `segment` first crosses one of `roads` that does not share its start,
/// moved onto the nearest tile of that road's raster so the two connect.
fn first_crossing(
    segment: &Segment,
    roads: &[Segment],
    width: usize,
    height: usize,
) -> Option<Point> {
    let (t, road) = roads
        .iter()
        .filter(|road| road.a.distance(segment.a) > 1e-6 && road.b.distance(segment.a) > 1e-6)
        .filter_map(|road| {
            segment
                .crossing(road)
                .filter(|&t| t > 1e-6)
                .map(|t| (t, road))
        })
        .min_by(|p, q| p.0.total_cmp(&q.0))?;

    let hit = Point::new(
        (segment.b.x - segment.a.x).mul_add(t, segment.a.x),
        (segment.b.y - segment.a.y).mul_add(t, segment.a.y),
    );
    let raster = line4(road.a.tile(width, height)?, road.b.tile(width, height)?);
    raster
        .into_iter()
        .map(Point::of_tile)
        .min_by(|p, q| p.distance(hit).total_cmp(&q.distance(hit)))
}

/// Rasterises `roads` as 4-connected lines; where roads overlap, the wider class wins.
fn draw(city: &mut CityGrid, roads: &[Segment]) {
    let (width, height) = (
        super::GetCoordinateBounds2D::width(city),
        super::GetCoordinateBounds2D::height(city),
    );
    for road in roads {
        let class = if road.highway {
            RoadClass::Highway
        } else {
            RoadClass::Street
        };
        let (Some(a), Some(b)) = (road.a.tile(width, height), road.b.tile(width, height)) else {
            continue;
        };

        for tile in line4(a, b) {
            let wider = city
                .get(tile)
                .and_then(CityTile::road)
                .map_or(class, |old| old.min(class));
            city.set(tile, CityTile::Road(wider));
        }
    }
}

/// The proposals waiting, ordered by delay and then by proposal order.
#[derive(Debug, Default)]
struct Queue {
    /// Delay and index into `proposals` of each waiting proposal, smallest first.
    heap: BinaryHeap<Reverse<(u32, usize)>>,
    /// Every proposal ever pushed.
    proposals: Vec<Segment>,
}

impl Queue {
    /// Adds `segment` with `delay`.
    fn push(&mut self, delay: u32, segment: Segment) {
        self.heap.push(Reverse((delay, self.proposals.len())));
        self.proposals.push(segment);
    }

    /// Removes and returns the proposal with the smallest delay, the oldest on ties.
    fn pop(&mut self) -> Option<(u32, Segment)> {
        let Reverse((delay, index)) = self.heap.pop()?;

        Some((delay, self.proposals[index]))
    }
}

/// Population density in `0..=1`: Perlin noise, falling off away from the map's centre.
struct Density {
    /// The noise field.
    noise: Noise,
    /// The map's centre.
    centre: Point,
    /// Distance from the centre to a corner.
    reach: f64,
}

impl Density {
    /// Creates the density of a `width` × `height` map for `seed`.
    fn new(seed: u64, width: usize, height: usize) -> Self {
        let centre = Point::new(coordinate(width) / 2.0, coordinate(height) / 2.0);

        Self {
            noise: Noise::new(seed ^ 0xC17),
            centre,
            reach: centre.distance(Point::new(0.0, 0.0)),
        }
    }

    /// Returns the density at `point`.
    fn at(&self, point: Point) -> f64 {
        let field = self
            .noise
            .fractal(point.x * 0.04, point.y * 0.04, 3, Noise::perlin)
            .mul_add(0.5, 0.5);
        let falloff = 1.0 - 0.6 * (point.distance(self.centre) / self.reach);

        (field * falloff).clamp(0.0, 1.0)
    }
}
