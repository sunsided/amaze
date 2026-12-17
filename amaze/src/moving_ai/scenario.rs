//! `.scen` scenarios: start and goal pairs with their optimal octile path length.

use super::{MovingAiError, MovingAiMap};
use crate::collections::BinaryHeap;
use crate::prelude_alloc::*;
use core::cmp::Ordering;
use core::fmt::Write as _;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

/// One pathfinding problem on a map, as one line of a `.scen` file.
#[derive(Debug, Clone, PartialEq)]
pub struct Scenario {
    /// Difficulty bucket: the optimal length divided by four, rounded down.
    pub bucket: usize,
    /// File name of the map the scenario belongs to.
    pub map: String,
    /// Width of the map in tiles.
    pub width: usize,
    /// Height of the map in tiles.
    pub height: usize,
    /// Start tile as `(x, y)`.
    pub start: (usize, usize),
    /// Goal tile as `(x, y)`.
    pub goal: (usize, usize),
    /// Length of a shortest 8-connected path that never cuts a blocked corner, with
    /// straight steps costing 1 and diagonal steps √2, rounded to the eight decimals a
    /// `.scen` file keeps, so written scenarios read back equal.
    pub optimal: f64,
}

impl Scenario {
    /// Returns `scenarios` as a `.scen` file: `version 1`, then one tab-separated line
    /// each, with the optimal length to eight decimals.
    #[must_use]
    pub fn write_all(scenarios: &[Self]) -> String {
        let mut text = String::from("version 1\n");
        for s in scenarios {
            let _ = writeln!(
                text,
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.8}",
                s.bucket,
                s.map,
                s.width,
                s.height,
                s.start.0,
                s.start.1,
                s.goal.0,
                s.goal.1,
                s.optimal
            );
        }

        text
    }

    /// Reads a `.scen` file; a missing `version` line is accepted.
    ///
    /// # Errors
    ///
    /// [`MovingAiError::Scenario`] with the line number of the first line that does not
    /// hold nine fields of the right types.
    pub fn parse_all(text: &str) -> Result<Vec<Self>, MovingAiError> {
        text.lines()
            .enumerate()
            .filter(|(_, line)| !line.trim().is_empty() && !line.starts_with("version"))
            .map(|(i, line)| Self::parse_line(line).ok_or(MovingAiError::Scenario(i + 1)))
            .collect()
    }

    /// Reads one scenario line, or returns `None`.
    fn parse_line(line: &str) -> Option<Self> {
        let fields: Vec<&str> = line.split('\t').map(str::trim).collect();
        let [bucket, map, width, height, sx, sy, gx, gy, optimal] = fields.as_slice() else {
            return None;
        };

        Some(Self {
            bucket: bucket.parse().ok()?,
            map: (*map).to_owned(),
            width: width.parse().ok()?,
            height: height.parse().ok()?,
            start: (sx.parse().ok()?, sy.parse().ok()?),
            goal: (gx.parse().ok()?, gy.parse().ok()?),
            optimal: optimal.parse().ok()?,
        })
    }
}

impl MovingAiMap {
    /// Returns up to `count` random scenarios on the map named `map_name`, each joining
    /// two different passable tiles that can reach each other. The same seed gives the
    /// same scenarios for the same map, independently of how the map was generated.
    ///
    /// Each scenario costs one octile Dijkstra from its start, which also gives its
    /// optimal length. At most `4 × count` starts are tried, so fewer scenarios come back
    /// when the map has no two connected tiles or most starts lie on isolated tiles.
    #[must_use]
    pub fn scenarios(&self, map_name: &str, count: usize, seed: u64) -> Vec<Scenario> {
        let passable: Vec<usize> = (0..self.width * self.height)
            .filter(|&i| self.is_passable(i % self.width, i / self.width))
            .collect();
        let mut rng = StdRng::seed_from_u64(seed);
        let mut scenarios = Vec::with_capacity(count.min(passable.len()));
        for _ in 0..count.saturating_mul(4) {
            if scenarios.len() == count || passable.len() < 2 {
                break;
            }

            let start = passable[rng.random_range(0..passable.len())];
            let distances = self.octile_distances(start);
            let reachable: Vec<usize> = passable
                .iter()
                .copied()
                .filter(|&i| i != start && distances[i].is_finite())
                .collect();
            if reachable.is_empty() {
                continue;
            }

            let goal = reachable[rng.random_range(0..reachable.len())];
            scenarios.push(self.scenario(map_name, start, goal, distances[goal]));
        }

        scenarios
    }

    /// Returns the scenario from tile index `start` to `goal` with length `optimal`.
    fn scenario(&self, map_name: &str, start: usize, goal: usize, optimal: f64) -> Scenario {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "optimal is finite and non-negative"
        )]
        let bucket = (optimal / 4.0) as usize;

        Scenario {
            bucket,
            map: map_name.to_owned(),
            width: self.width,
            height: self.height,
            start: (start % self.width, start / self.width),
            goal: (goal % self.width, goal / self.width),
            optimal: (optimal * 1e8).round() / 1e8,
        }
    }

    /// Returns the octile distance from tile index `source` to every tile, infinite where
    /// unreachable. Diagonal steps need both orthogonal neighbours passable.
    pub(crate) fn octile_distances(&self, source: usize) -> Vec<f64> {
        let mut distances = vec![f64::INFINITY; self.width * self.height];
        let mut queue = BinaryHeap::from([Entry(0.0, source)]);
        distances[source] = 0.0;
        while let Some(Entry(distance, at)) = queue.pop() {
            if distance > distances[at] {
                continue;
            }

            for (next, cost) in self.moves(at) {
                if distance + cost < distances[next] {
                    distances[next] = distance + cost;
                    queue.push(Entry(distance + cost, next));
                }
            }
        }

        distances
    }

    /// Returns the tiles one legal move from tile index `at`, with the move's cost.
    fn moves(&self, at: usize) -> impl Iterator<Item = (usize, f64)> + '_ {
        let (x, y) = (at % self.width, at / self.width);
        let open = move |dx: isize, dy: isize| {
            let (nx, ny) = (x.checked_add_signed(dx)?, y.checked_add_signed(dy)?);
            self.is_passable(nx, ny).then_some(ny * self.width + nx)
        };

        [
            (0, -1),
            (1, 0),
            (0, 1),
            (-1, 0),
            (1, -1),
            (1, 1),
            (-1, 1),
            (-1, -1),
        ]
        .into_iter()
        .filter_map(move |(dx, dy)| {
            let next = open(dx, dy)?;
            if dx == 0 || dy == 0 {
                return Some((next, 1.0));
            }

            (open(dx, 0).is_some() && open(0, dy).is_some())
                .then_some((next, core::f64::consts::SQRT_2))
        })
    }
}

/// A queue entry ordered so that [`BinaryHeap`] pops the smallest distance first.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Entry(f64, usize);

impl Eq for Entry {}

impl Ord for Entry {
    fn cmp(&self, other: &Self) -> Ordering {
        other.0.total_cmp(&self.0).then(self.1.cmp(&other.1))
    }
}

impl PartialOrd for Entry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
