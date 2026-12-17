//! Crowds and traffic: many agents with collision-free paths on a dungeon or city,
//! planned with [`mapf-search`](https://sunsided.github.io/planning-and-search/crates/mapf-search/).

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use crate::city::CityGrid;
use crate::collections::VecDeque;
use crate::dungeon::DungeonGrid;
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use mapf_search::{
    Agent, Graph as _, Grid, Instance, Limits, MapfResult, Objective, WhcaConfig, cbs, pibt,
    whca_star,
};
use rand::SeedableRng;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;

/// How a [`Crowd`] is planned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Planner {
    /// Priority inheritance with backtracking: one step for every agent at a time. Very
    /// fast and good for hundreds of agents, but neither optimal nor complete.
    Pibt,
    /// Windowed hierarchical cooperative A*: agents reserve their next steps in turn and
    /// replan as they move. Fast; neither optimal nor complete.
    Whca,
    /// Conflict-based search: the plan with the least total moves and waits. Only for a
    /// few agents on small maps.
    Cbs,
}

/// Collision-free paths for agents that walk from random starts to random goals: no two
/// agents share a tile at the same time or swap tiles in one step. Time is discrete;
/// each step an agent moves to a neighbouring tile or waits, and after its path ends it
/// waits at its goal.
///
/// Needs the `crowds` feature.
///
/// # Examples
///
/// ```
/// use amaze::crowds::{Crowd, Planner};
/// use amaze::dungeon::CaveDungeon;
///
/// let cave = CaveDungeon::new(2).generate(48, 32);
/// let crowd = Crowd::on_dungeon(&cave, 20, 7, Planner::Pibt).expect("the cave has room");
/// assert_eq!(crowd.paths().len(), 20);
/// assert_eq!(crowd.positions_at(0).len(), 20);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crowd {
    /// One path per agent, from its start to its goal.
    paths: Vec<Vec<GridCoord2D>>,
    /// Sum over the agents of their shortest path lengths when alone on the map.
    free_flow: usize,
}

impl Crowd {
    /// Plans `agents` agents on the floor of `dungeon`.
    ///
    /// `None` when the dungeon's largest floor region has fewer than twice as many tiles
    /// as agents, or the planner gives up; see [`Crowd::plan`].
    #[must_use]
    pub fn on_dungeon(
        dungeon: &DungeonGrid,
        agents: usize,
        seed: u64,
        planner: Planner,
    ) -> Option<Self> {
        Self::plan(
            dungeon.width(),
            dungeon.height(),
            |c| dungeon.is_floor(c),
            agents,
            seed,
            planner,
        )
    }

    /// Plans `agents` vehicles on the roads of `city`, for traffic; `None` as for
    /// [`Crowd::on_dungeon`].
    #[must_use]
    pub fn on_roads(city: &CityGrid, agents: usize, seed: u64, planner: Planner) -> Option<Self> {
        Self::plan(
            city.width(),
            city.height(),
            |c| city.get(c).and_then(crate::city::CityTile::road).is_some(),
            agents,
            seed,
            planner,
        )
    }

    /// Plans `agents` agents on a `width × height` map where `open` tells which tiles can
    /// be walked. Starts and goals are drawn with `seed` from the largest 4-connected
    /// open region, all different, and drawn anew up to 8 times when the planner gives up.
    /// `None` when that region has fewer than twice as many tiles as agents, or the
    /// planner gives up on every draw.
    #[must_use]
    pub fn plan(
        width: usize,
        height: usize,
        open: impl Fn(GridCoord2D) -> bool,
        agents: usize,
        seed: u64,
        planner: Planner,
    ) -> Option<Self> {
        let region = largest_region(width, height, &open);
        if agents == 0 || region.len() < 2 * agents {
            return None;
        }

        let mut grid = Grid::new(width, height);
        for y in 0..height {
            for x in 0..width {
                if !open(GridCoord2D::new(x, y)) {
                    grid.block(x, y);
                }
            }
        }

        let mut rng = StdRng::seed_from_u64(seed);
        let mut tiles = region;
        let (paths, free_flow) = (0..DRAWS).find_map(|_| {
            tiles.shuffle(&mut rng);
            plan_draw(&grid, &tiles[..2 * agents], planner)
        })?;

        Some(Self { paths, free_flow })
    }

    /// Returns every agent's path, from start to goal.
    #[must_use]
    pub fn paths(&self) -> &[Vec<GridCoord2D>] {
        &self.paths
    }

    /// Returns the number of steps until every agent stands at its goal.
    #[must_use]
    pub fn makespan(&self) -> usize {
        self.paths
            .iter()
            .map(|p| p.len().saturating_sub(1))
            .max()
            .unwrap_or(0)
    }

    /// Returns how much the agents slow each other down: the moves and waits of all agents
    /// until each reaches its goal (the sum of costs), divided by the sum of their shortest
    /// path lengths when alone, for the draw of starts and goals that the planner solved.
    /// 1 means nobody had to wait or detour; as a measure of how hard a map is for
    /// multi-agent pathfinding it grows with chokepoints and dead ends.
    #[must_use]
    #[expect(clippy::cast_precision_loss, reason = "step counts are small")]
    pub fn delay(&self) -> f64 {
        let costs: usize = self.paths.iter().map(|p| p.len().saturating_sub(1)).sum();

        if self.free_flow == 0 {
            1.0
        } else {
            costs as f64 / self.free_flow as f64
        }
    }

    /// Returns where every agent stands at step `time`; agents that have arrived wait at
    /// their goal.
    #[must_use]
    pub fn positions_at(&self, time: usize) -> Vec<GridCoord2D> {
        self.paths
            .iter()
            .map(|path| path[time.min(path.len() - 1)])
            .collect()
    }

    /// Returns where every agent is at a fractional `time`, between two steps, as tile
    /// centres in tile units, for smooth animation.
    #[must_use]
    pub fn positions_between(&self, time: f32) -> Vec<(f32, f32)> {
        let time = time.max(0.0);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "time is a step count"
        )]
        let step = (time.floor() as usize).min(self.makespan());
        let t = if step == self.makespan() {
            0.0
        } else {
            time - time.floor()
        };
        let centre = |c: GridCoord2D| {
            #[expect(clippy::cast_precision_loss, reason = "map sizes are small")]
            let point = (c.x as f32 + 0.5, c.y as f32 + 0.5);
            point
        };
        let (now, next) = (self.positions_at(step), self.positions_at(step + 1));

        now.into_iter()
            .zip(next)
            .map(|(a, b)| {
                let ((ax, ay), (bx, by)) = (centre(a), centre(b));
                ((bx - ax).mul_add(t, ax), (by - ay).mul_add(t, ay))
            })
            .collect()
    }
}

/// How often starts and goals are drawn anew when the planner gives up; incomplete
/// planners fail on some draws, when an agent waits at its goal in a corridor others need.
const DRAWS: usize = 8;

/// Plans agents that walk from `tiles[2i]` to `tiles[2i + 1]`, and returns their paths
/// with the sum of their shortest path lengths when alone, or `None` when the planner
/// gives up.
fn plan_draw(
    grid: &Grid,
    tiles: &[GridCoord2D],
    planner: Planner,
) -> Option<(Vec<Vec<GridCoord2D>>, usize)> {
    let agents: Vec<Agent> = tiles
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| Agent {
            start: grid.vertex(pair[0].x, pair[0].y),
            goal: grid.vertex(pair[1].x, pair[1].y),
        })
        .collect();
    let free_flow = agents
        .iter()
        .map(|a| distance(grid, a.start, a.goal))
        .sum::<Option<usize>>()?;
    let instance = Instance::new(grid.clone(), agents).ok()?;
    let result = solve(&instance, planner);
    let to_coord = |&v: &usize| {
        let (x, y) = grid.cell(v);
        GridCoord2D::new(x, y)
    };
    let paths = result
        .solution()?
        .paths
        .iter()
        .map(|path| path.iter().map(to_coord).collect())
        .collect();

    Some((paths, free_flow))
}

/// Returns the number of steps on a shortest path from `from` to `to`, or `None` when
/// `to` cannot be reached.
fn distance(grid: &Grid, from: usize, to: usize) -> Option<usize> {
    let mut steps = vec![usize::MAX; grid.vertex_count()];
    steps[from] = 0;
    let mut queue = VecDeque::from([from]);
    while let Some(at) = queue.pop_front() {
        if at == to {
            return Some(steps[at]);
        }

        grid.neighbors(at, |next| {
            if steps[next] == usize::MAX {
                steps[next] = steps[at] + 1;
                queue.push_back(next);
            }
        });
    }

    None
}

/// Runs `planner` on `instance` with a budget that keeps it interactive.
fn solve(instance: &Instance<Grid>, planner: Planner) -> MapfResult {
    match planner {
        Planner::Pibt => pibt(instance, Limits::expansions(10_000)),
        Planner::Whca => whca_star(instance, WhcaConfig::default(), Limits::expansions(10_000)),
        Planner::Cbs => cbs(instance, Objective::SumOfCosts, Limits::expansions(5_000)),
    }
}

/// Returns the tiles of the largest 4-connected region of open tiles, row by row.
fn largest_region(
    width: usize,
    height: usize,
    open: &impl Fn(GridCoord2D) -> bool,
) -> Vec<GridCoord2D> {
    let mut seen = vec![false; width * height];
    let mut best = Vec::new();
    for start in 0..width * height {
        let coord = GridCoord2D::new(start % width, start / width);
        if seen[start] || !open(coord) {
            continue;
        }

        seen[start] = true;
        let mut region = vec![coord];
        let mut queue = VecDeque::from([coord]);
        while let Some(at) = queue.pop_front() {
            for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
                let (Some(x), Some(y)) = (at.x.checked_add_signed(dx), at.y.checked_add_signed(dy))
                else {
                    continue;
                };
                let next = GridCoord2D::new(x, y);
                if x < width && y < height && !seen[y * width + x] && open(next) {
                    seen[y * width + x] = true;
                    region.push(next);
                    queue.push_back(next);
                }
            }
        }

        if region.len() > best.len() {
            best = region;
        }
    }

    best.sort_unstable_by_key(|c| (c.y, c.x));

    best
}
