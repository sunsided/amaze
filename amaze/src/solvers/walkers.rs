//! Maze walkers for any topology: solvers that only see the cell they stand in, so their
//! walk can be animated step by step.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use crate::collections::{HashMap, HashSet, VecDeque};
use crate::topology::{CellId, PassageGrid, Topology};
use core::f32::consts::TAU;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{RngExt, SeedableRng};

/// The route a walker took and the path it found.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Walk {
    /// Every cell the walker stood in, in order, from the start to where it stopped.
    pub steps: Vec<CellId>,
    /// The path from the start to the goal the walk proves, without detours.
    pub path: Vec<CellId>,
}

/// Which hand a [`WallFollower`] keeps on the wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hand {
    /// Prefer right turns.
    Right,
    /// Prefer left turns.
    Left,
}

/// The wall follower: keep one hand on the wall and walk. At every cell it takes the
/// passage the hand reaches first, measured by the angle between the cells' centres, so it
/// works on every topology. It solves every maze whose start and goal lie on the same
/// wall; it gives up when it comes back to a cell from the same side, which means it is
/// circling an island.
///
/// # Examples
///
/// ```
/// use amaze::generators::{MazeGenerator, RecursiveBacktracker};
/// use amaze::solvers::{Hand, WallFollower};
/// use amaze::topology::SquareTopology;
///
/// let maze = RecursiveBacktracker::new(2).generate(SquareTopology::new(10, 10));
/// let walk = WallFollower::new(Hand::Left).solve(&maze, 0, 99).unwrap();
/// assert_eq!(walk.path.first(), Some(&0));
/// assert_eq!(walk.path.last(), Some(&99));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WallFollower {
    /// The hand kept on the wall.
    hand: Hand,
}

impl WallFollower {
    /// Creates a wall follower keeping `hand` on the wall.
    #[must_use]
    pub const fn new(hand: Hand) -> Self {
        Self { hand }
    }

    /// Walks from `start` until it reaches `goal`; `None` when it circles without reaching
    /// it.
    ///
    /// # Panics
    ///
    /// Panics when `start` is out of range.
    #[must_use]
    pub fn solve<T: Topology>(
        &self,
        grid: &PassageGrid<T>,
        start: CellId,
        goal: CellId,
    ) -> Option<Walk> {
        let topology = grid.topology();
        let mut steps = vec![start];
        let mut seen = HashSet::new();
        let (mut at, mut from) = (start, None);
        while at != goal {
            // Before the first step, pretend to have come from the west.
            let back = from.map_or(core::f32::consts::PI, |previous| {
                angle(topology, at, previous)
            });
            let next = grid.open_neighbours(at).min_by(|&a, &b| {
                let turn = |n: CellId| match self.hand {
                    Hand::Right => sweep(back, angle(topology, at, n)),
                    Hand::Left => sweep(angle(topology, at, n), back),
                };
                turn(a).total_cmp(&turn(b))
            })?;

            if !seen.insert((at, next)) {
                return None;
            }

            (from, at) = (Some(at), next);
            steps.push(at);
        }

        let path = shortest_within(grid, &steps, start, goal);
        Some(Walk { steps, path })
    }
}

/// Trémaux's algorithm: mark every passage each time it is walked. Arriving at a cell seen
/// before through a passage walked for the first time, turn back. Otherwise take a random
/// unmarked passage, or failing that a passage marked once, never one marked twice. It
/// always finds the goal when one is reachable, walks each passage at most twice, and the
/// passages marked once form a path from start to goal.
///
/// # Examples
///
/// ```
/// use amaze::generators::{MazeGenerator, Wilson};
/// use amaze::solvers::Tremaux;
/// use amaze::topology::HexTopology;
///
/// let maze = Wilson::new(3).generate(HexTopology::new(8, 8));
/// let walk = Tremaux::new(1).solve(&maze, 0, 63).unwrap();
/// assert_eq!(walk.path.len(), maze.distances(0)[63].unwrap() + 1);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tremaux {
    /// Seed for choosing among unmarked passages.
    seed: u64,
}

impl Tremaux {
    /// Creates a Trémaux walker choosing among unmarked passages with `seed`.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self { seed }
    }

    /// Walks from `start` until it reaches `goal`; `None` when the goal cannot be reached.
    ///
    /// # Panics
    ///
    /// Panics when `start` is out of range.
    #[must_use]
    pub fn solve<T: Topology>(
        &self,
        grid: &PassageGrid<T>,
        start: CellId,
        goal: CellId,
    ) -> Option<Walk> {
        let mut rng = StdRng::seed_from_u64(self.seed);
        let mut marks: HashMap<(CellId, CellId), u8> = HashMap::new();
        let mark = |marks: &HashMap<(CellId, CellId), u8>, a: CellId, b: CellId| {
            marks.get(&(a.min(b), a.max(b))).copied().unwrap_or(0)
        };
        let mut steps = vec![start];
        let mut seen = HashSet::from([start]);
        let (mut at, mut from): (CellId, Option<CellId>) = (start, None);
        while at != goal {
            let known = !seen.insert(at);
            // A known cell reached through a passage walked for the first time: turn back.
            let back = from.filter(|&b| known && mark(&marks, at, b) == 1);
            let next = match back {
                Some(back) => back,
                None => {
                    let exits: Vec<CellId> = grid.open_neighbours(at).collect();
                    let least = exits.iter().map(|&n| mark(&marks, at, n)).min()?;
                    let choices: Vec<CellId> = exits
                        .into_iter()
                        .filter(|&n| least < 2 && mark(&marks, at, n) == least)
                        .collect();
                    if choices.is_empty() {
                        return None;
                    }

                    choices[rng.random_range(0..choices.len())]
                }
            };

            *marks.entry((at.min(next), at.max(next))).or_default() += 1;
            (from, at) = (Some(at), next);
            steps.push(at);
        }

        let once: Vec<(CellId, CellId)> = marks
            .iter()
            .filter(|&(_, &m)| m == 1)
            .map(|(&link, _)| link)
            .collect();
        let path = path_over(&once, start, goal);
        debug_assert!(
            !path.is_empty(),
            "the once-marked passages join start and goal"
        );

        Some(Walk { steps, path })
    }
}

/// Random depth-first search: from the start, step to a uniformly random unvisited
/// neighbour, and step back when there is none, until an exit is reached. Gladkov and Pak
/// (2024, arXiv 2408.00978) prove a surprise about it: in a planar maze whose rooms have
/// at most three doors, entered at a dead end on the border and with two exits at dead
/// ends on the border, each exit comes first with probability one half, however near or
/// far it is. Away from those conditions the odds can differ.
///
/// # Examples
///
/// ```
/// use amaze::generators::{MazeGenerator, Wilson};
/// use amaze::solvers::RandomDepthFirst;
/// use amaze::topology::SquareTopology;
///
/// let maze = Wilson::new(1).generate(SquareTopology::new(6, 6));
/// let (exit, walk) = RandomDepthFirst::new(4).explore(&maze, 14, &[0, 35]).unwrap();
/// assert_eq!(walk.steps.last(), Some(&[0, 35][exit]));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RandomDepthFirst {
    /// Seed of the random neighbour order.
    seed: u64,
}

impl RandomDepthFirst {
    /// Creates a random depth-first search with `seed`.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self { seed }
    }

    /// Searches from `start` until it stands on one of `exits`; returns that exit's index
    /// in `exits` and the walk, or `None` when no exit is reachable.
    ///
    /// # Panics
    ///
    /// Panics when `start` is out of range.
    #[must_use]
    pub fn explore<T: Topology>(
        &self,
        grid: &PassageGrid<T>,
        start: CellId,
        exits: &[CellId],
    ) -> Option<(usize, Walk)> {
        let mut rng = StdRng::seed_from_u64(self.seed);
        let mut visited = HashSet::from([start]);
        let mut stack = vec![start];
        let mut steps = vec![start];
        while let Some(&at) = stack.last() {
            if let Some(exit) = exits.iter().position(|&e| e == at) {
                return Some((exit, Walk { steps, path: stack }));
            }

            let mut fresh: Vec<CellId> = grid
                .open_neighbours(at)
                .filter(|n| !visited.contains(n))
                .collect();
            fresh.shuffle(&mut rng);
            match fresh.first() {
                Some(&next) => {
                    visited.insert(next);
                    stack.push(next);
                    steps.push(next);
                }
                None => {
                    stack.pop();
                    if let Some(&back) = stack.last() {
                        steps.push(back);
                    }
                }
            }
        }

        None
    }
}

/// Returns the angle from `from`'s centre to `to`'s centre, in `0..TAU`; `y` grows
/// downwards, so angles grow clockwise on screen.
fn angle<T: Topology>(topology: &T, from: CellId, to: CellId) -> f32 {
    let (a, b) = (topology.cell_centre(from), topology.cell_centre(to));
    wrap_angle((b.y - a.y).atan2(b.x - a.x))
}

/// Wraps `angle` into `0..TAU`, as `f32::rem_euclid` would; `core` lacks that.
fn wrap_angle(angle: f32) -> f32 {
    let wrapped = angle % TAU;
    if wrapped < 0.0 {
        wrapped + TAU
    } else {
        wrapped
    }
}

/// Returns how far to sweep from angle `from` back to angle `to`, in `(0, TAU]`: going
/// back the way one came is the full turn.
fn sweep(from: f32, to: f32) -> f32 {
    let turn = wrap_angle(from - to);
    if turn < 1e-4 { TAU } else { turn }
}

/// Returns the shortest path from `start` to `goal` over the passages the walk used.
fn shortest_within<T: Topology>(
    grid: &PassageGrid<T>,
    steps: &[CellId],
    start: CellId,
    goal: CellId,
) -> Vec<CellId> {
    let links: Vec<(CellId, CellId)> = steps
        .windows(2)
        .filter(|pair| grid.open_neighbours(pair[0]).any(|n| n == pair[1]))
        .map(|pair| (pair[0], pair[1]))
        .collect();

    path_over(&links, start, goal)
}

/// Returns the shortest path from `start` to `goal` over `links`, empty when none.
fn path_over(links: &[(CellId, CellId)], start: CellId, goal: CellId) -> Vec<CellId> {
    let mut adjacency: HashMap<CellId, Vec<CellId>> = HashMap::new();
    for &(a, b) in links {
        adjacency.entry(a).or_default().push(b);
        adjacency.entry(b).or_default().push(a);
    }

    let mut parent = HashMap::from([(start, start)]);
    let mut queue = VecDeque::from([start]);
    while let Some(at) = queue.pop_front() {
        for &next in adjacency.get(&at).into_iter().flatten() {
            if let crate::collections::hash_map::Entry::Vacant(entry) = parent.entry(next) {
                entry.insert(at);
                queue.push_back(next);
            }
        }
    }

    if !parent.contains_key(&goal) {
        return Vec::new();
    }

    let mut path = vec![goal];
    while let Some(&back) = path
        .last()
        .filter(|&&c| c != start)
        .and_then(|c| parent.get(c))
    {
        path.push(back);
    }

    path.reverse();
    path
}
