//! Path search on any topology through the
//! [`heuristic-search`](https://sunsided.github.io/planning-and-search/crates/heuristic-search/)
//! crate: A*, bidirectional Dijkstra, and LRTA*, a real-time agent that walks a maze it
//! does not know and learns from every trial.
//!
//! Edges cost the distance between cell centres in thousandths, rounded up, and the
//! heuristic is the straight-line distance rounded down, so it never overestimates and
//! A* finds a shortest path on any topology.
//!
//! # Examples
//!
//! ```
//! use amaze::generators::{MazeGenerator, Wilson};
//! use amaze::planning::{RealTimeAgent, shortest_path};
//! use amaze::topology::{SquareTopology, Topology};
//!
//! let maze = Wilson::new(5).generate(SquareTopology::new(12, 8));
//! let goal = maze.topology().cell_count() - 1;
//! let path = shortest_path(&maze, 0, goal).expect("a perfect maze joins every cell");
//!
//! // The agent learns from each walk until it takes a shortest path.
//! let mut agent = RealTimeAgent::new(&maze, 0, goal);
//! let converged = (1..=200).find(|_| agent.trial().as_ref() == Some(&path));
//! assert!(converged.is_some());
//! ```

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use crate::topology::{CellId, PassageGrid, Point2, Topology};
use heuristic_search::{
    LearnedHeuristic, Limits, Predecessors, Successors, a_star, bidirectional_dijkstra,
    heuristic_fn, lrta_star,
};

/// Scale of edge costs: one unit of cell-centre distance is this many cost units.
const SCALE: f32 = 1000.0;

/// A passage grid seen as a search graph: cells are states, open passages are edges both
/// ways, and an edge's action is the cell it leads to.
#[derive(Debug)]
pub struct PassageGraph<'a, T: Topology> {
    /// The grid whose open passages are the edges.
    grid: &'a PassageGrid<T>,
}

impl<T: Topology> Clone for PassageGraph<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Topology> Copy for PassageGraph<'_, T> {}

impl<'a, T: Topology> PassageGraph<'a, T> {
    /// Wraps `grid`.
    #[must_use]
    pub const fn new(grid: &'a PassageGrid<T>) -> Self {
        Self { grid }
    }

    /// Returns the cost of the edge between neighbouring cells `a` and `b`.
    fn cost(&self, a: CellId, b: CellId) -> u32 {
        scaled(distance(self.centre(a), self.centre(b)), f32::ceil)
    }

    /// Returns the straight-line estimate from `cell` to `goal`; never more than the cost
    /// of any path between them.
    fn estimate(&self, cell: CellId, goal: CellId) -> u32 {
        scaled(distance(self.centre(cell), self.centre(goal)), f32::floor)
    }

    /// Returns the centre of `cell`.
    fn centre(&self, cell: CellId) -> Point2 {
        self.grid.topology().cell_centre(cell)
    }
}

impl<T: Topology> Successors for PassageGraph<'_, T> {
    type State = CellId;
    type Action = CellId;
    type Cost = u32;

    fn successors(&self, cell: &CellId, mut emit: impl FnMut(CellId, CellId, u32)) {
        for next in self.grid.open_neighbours(*cell) {
            emit(next, next, self.cost(*cell, next));
        }
    }
}

impl<T: Topology> Predecessors for PassageGraph<'_, T> {
    type Node = CellId;
    type Action = CellId;
    type Cost = u32;

    fn predecessors(&self, cell: &CellId, mut emit: impl FnMut(CellId, CellId, u32)) {
        for previous in self.grid.open_neighbours(*cell) {
            emit(*cell, previous, self.cost(previous, *cell));
        }
    }
}

/// Returns a shortest path from `start` to `goal` with A*, both included, or `None` when
/// no path joins them or either is no cell of the grid.
#[must_use]
pub fn shortest_path<T: Topology>(
    grid: &PassageGrid<T>,
    start: CellId,
    goal: CellId,
) -> Option<Vec<CellId>> {
    if !contains(grid, start) || !contains(grid, goal) {
        return None;
    }

    let graph = PassageGraph::new(grid);
    let heuristic = heuristic_fn(|cell: &CellId| Some(graph.estimate(*cell, goal)));
    let at_goal = |cell: &CellId| *cell == goal;

    a_star(&graph, start, &at_goal, heuristic, Limits::NONE)
        .solution()
        .map(|solution| solution.states.clone())
}

/// Returns a shortest path from `start` to `goal` with bidirectional Dijkstra, searching
/// from both ends until the frontiers meet, or `None` as for [`shortest_path`].
#[must_use]
pub fn shortest_path_bidirectional<T: Topology>(
    grid: &PassageGrid<T>,
    start: CellId,
    goal: CellId,
) -> Option<Vec<CellId>> {
    if !contains(grid, start) || !contains(grid, goal) {
        return None;
    }

    bidirectional_dijkstra(&PassageGraph::new(grid), start, [goal], Limits::NONE)
        .solution()
        .map(|solution| solution.states.clone())
}

/// An LRTA* agent: it sees only the passages of the cell it stands on, steps towards the
/// neighbour that looks cheapest, and raises its estimate of the cell it leaves. Each
/// [`RealTimeAgent::trial`] walks from start to goal once, keeping what it learned, so
/// the walks shrink until they follow a shortest path.
#[derive(Debug)]
pub struct RealTimeAgent<'a, T: Topology> {
    /// The maze the agent walks.
    graph: PassageGraph<'a, T>,
    /// Where every trial starts.
    start: CellId,
    /// Where every trial ends.
    goal: CellId,
    /// The learned estimates, seeded with the straight-line distance.
    table: LearnedHeuristic<CellId, u32, Estimate<'a, T>>,
}

impl<'a, T: Topology> RealTimeAgent<'a, T> {
    /// Creates an agent that walks `grid` from `start` to `goal` and has learned nothing.
    #[must_use]
    pub fn new(grid: &'a PassageGrid<T>, start: CellId, goal: CellId) -> Self {
        let graph = PassageGraph::new(grid);

        Self {
            graph,
            start,
            goal,
            table: LearnedHeuristic::new(Estimate { graph, goal }),
        }
    }

    /// Walks from start to goal once and returns the cells visited, start and goal
    /// included, with every detour and backtrack. `None` when the goal cannot be reached
    /// or either end is no cell of the grid.
    pub fn trial(&mut self) -> Option<Vec<CellId>> {
        if !contains(self.graph.grid, self.start) || !contains(self.graph.grid, self.goal) {
            return None;
        }

        let goal = self.goal;
        let at_goal = |cell: &CellId| *cell == goal;
        let budget = Limits::expansions(walk_limit(self.graph.grid));

        lrta_star(&self.graph, self.start, &at_goal, &mut self.table, budget)
            .solution()
            .map(|solution| solution.states.clone())
    }

    /// Returns what the agent has learned about the cost from `cell` to the goal, in cost
    /// units (thousandths of a cell-centre distance): `None` until it has updated the
    /// cell's estimate, for fog-of-war views of what it knows.
    #[must_use]
    pub fn learned(&self, cell: CellId) -> Option<u32> {
        self.table.learned(&cell).flatten()
    }
}

/// The straight-line heuristic an agent starts from.
#[derive(Debug)]
struct Estimate<'a, T: Topology> {
    /// The graph whose cell centres give the distances.
    graph: PassageGraph<'a, T>,
    /// The cell the estimate measures towards.
    goal: CellId,
}

impl<T: Topology> heuristic_search::Heuristic<CellId, u32> for Estimate<'_, T> {
    fn estimate(&mut self, cell: &CellId) -> Option<u32> {
        Some(self.graph.estimate(*cell, self.goal))
    }
}

/// Returns whether `cell` is a cell of `grid`.
fn contains<T: Topology>(grid: &PassageGrid<T>, cell: CellId) -> bool {
    cell < grid.topology().cell_count()
}

/// Returns an expansion budget that a single LRTA* trial on `grid` stays within unless the
/// goal is unreachable: a trial can revisit each cell many times while it learns.
fn walk_limit<T: Topology>(grid: &PassageGrid<T>) -> u64 {
    let cells = u64::try_from(grid.topology().cell_count()).unwrap_or(u64::MAX);

    cells.saturating_mul(cells).saturating_add(64)
}

/// Returns the distance between `a` and `b`.
fn distance(a: Point2, b: Point2) -> f32 {
    (b.x - a.x).hypot(b.y - a.y)
}

/// Returns `length` in cost units, rounded with `round`.
fn scaled(length: f32, round: fn(f32) -> f32) -> u32 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "cell distances are small and non-negative"
    )]
    let units = round(length * SCALE) as u32;

    units
}
