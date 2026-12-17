//! Pullen's texture measures of a maze on any topology.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use crate::topology::{CellId, PassageGrid, Point2, Topology};

/// Pullen's texture measures of a maze on any [`Topology`], from
/// [Maze Algorithms](https://www.astrolog.org/labyrnth/algrithm.htm). Each one is a ratio,
/// so mazes of different sizes compare.
///
/// # Examples
///
/// ```
/// use amaze::generators::{MazeGenerator, RecursiveBacktracker, Wilson};
/// use amaze::stats::Texture;
/// use amaze::topology::SquareTopology;
///
/// let backtracker = Texture::measure(&RecursiveBacktracker::new(1).generate(SquareTopology::new(30, 30)));
/// let wilson = Texture::measure(&Wilson::new(1).generate(SquareTopology::new(30, 30)));
///
/// // The backtracker's long winding corridors: fewer dead ends, more river.
/// assert!(backtracker.dead_end_ratio < wilson.dead_end_ratio);
/// assert!(backtracker.river > wilson.river);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Texture {
    /// Share of cells with exactly one passage.
    pub dead_end_ratio: f64,
    /// Share of cells with three or more passages, where the maze branches.
    pub branching: f64,
    /// Mean length in cells of the corridor runs, chains of cells with exactly two
    /// passages: Pullen's "river". High values mean long winding corridors with few
    /// branches, low values many short side branches.
    pub river: f64,
    /// Horizontal minus vertical passages over all passages, `-1..=1`: positive when the
    /// maze runs left to right more than up and down. A passage counts as horizontal when
    /// the line between the cells' centres is closer to horizontal.
    pub bias: f64,
    /// Share of cells on the solution path.
    pub solution_ratio: f64,
    /// Turns per step along the solution path, `0..=1`.
    pub turns_per_step: f64,
}

impl Texture {
    /// The CSV column names of [`Self::to_csv_row`], comma separated.
    pub const CSV_HEADER: &'static str =
        "dead_end_ratio,branching,river,bias,solution_ratio,turns_per_step";

    /// Returns the measures as one CSV row, in the order of [`Self::CSV_HEADER`].
    #[must_use]
    pub fn to_csv_row(&self) -> String {
        format!(
            "{},{},{},{},{},{}",
            self.dead_end_ratio,
            self.branching,
            self.river,
            self.bias,
            self.solution_ratio,
            self.turns_per_step
        )
    }

    /// Measures `grid`, with the solution path between the two cells farthest apart (see
    /// [`PassageGrid::diameter`]). An empty grid measures all zeros.
    #[must_use]
    pub fn measure<T: Topology>(grid: &PassageGrid<T>) -> Self {
        if grid.topology().cell_count() == 0 {
            return Self::default();
        }

        let (start, goal, _) = grid.diameter(0);
        Self::measure_between(grid, start, goal)
    }

    /// Measures `grid`, with the solution path from `start` to `goal`; the solution
    /// measures are 0 when no path joins them.
    ///
    /// # Panics
    ///
    /// Panics when `start` or `goal` is out of range.
    #[must_use]
    pub fn measure_between<T: Topology>(
        grid: &PassageGrid<T>,
        start: CellId,
        goal: CellId,
    ) -> Self {
        let topology = grid.topology();
        let cells = topology.cell_count();
        let degrees: Vec<usize> = topology.cells().map(|cell| grid.degree(cell)).collect();
        let share = |count: usize| ratio(count, cells);
        let path = solution(grid, start, goal);

        Self {
            dead_end_ratio: share(degrees.iter().filter(|&&d| d == 1).count()),
            branching: share(degrees.iter().filter(|&&d| d >= 3).count()),
            river: river(grid, &degrees),
            bias: bias(grid),
            solution_ratio: share(path.len()),
            turns_per_step: turns(topology, &path),
        }
    }
}

/// Returns `count / total`, or 0 for an empty total.
fn ratio(count: usize, total: usize) -> f64 {
    if total == 0 {
        return 0.0;
    }

    to_f64(count) / to_f64(total)
}

/// Converts a count to `f64`; counts here stay far below 2^52.
fn to_f64(count: usize) -> f64 {
    f64::from(u32::try_from(count).unwrap_or(u32::MAX))
}

/// Returns the cells of the shortest path from `start` to `goal`, empty when none exists.
fn solution<T: Topology>(grid: &PassageGrid<T>, start: CellId, goal: CellId) -> Vec<CellId> {
    let distances = grid.distances(goal);
    let Some(mut left) = distances[start] else {
        return Vec::new();
    };

    let mut path = vec![start];
    let mut at = start;
    while left > 0 {
        left -= 1;
        at = grid
            .open_neighbours(at)
            .find(|&next| distances[next] == Some(left))
            .expect("a distance map always has a neighbour one step closer");
        path.push(at);
    }

    path
}

/// Returns the mean number of cells in the maximal chains of two-passage cells, or 0 when
/// there are none.
fn river<T: Topology>(grid: &PassageGrid<T>, degrees: &[usize]) -> f64 {
    let mut seen = vec![false; degrees.len()];
    let (mut runs, mut cells) = (0, 0);
    for cell in 0..degrees.len() {
        if degrees[cell] != 2 || seen[cell] {
            continue;
        }

        runs += 1;
        let mut stack = vec![cell];
        seen[cell] = true;
        while let Some(at) = stack.pop() {
            cells += 1;
            for next in grid.open_neighbours(at) {
                if degrees[next] == 2 && !seen[next] {
                    seen[next] = true;
                    stack.push(next);
                }
            }
        }
    }

    ratio(cells, runs)
}

/// Returns horizontal minus vertical passages over all passages.
fn bias<T: Topology>(grid: &PassageGrid<T>) -> f64 {
    let topology = grid.topology();
    let (mut horizontal, mut vertical) = (0, 0);
    for cell in topology.cells() {
        // Each passage once, from its lower cell.
        for next in grid.open_neighbours(cell).filter(|&next| next > cell) {
            let (dx, dy) = delta(topology.cell_centre(cell), topology.cell_centre(next));
            if dx.abs() > dy.abs() {
                horizontal += 1;
            } else if dy.abs() > dx.abs() {
                vertical += 1;
            }
        }
    }

    let (h, v) = (to_f64(horizontal), to_f64(vertical));
    if h + v == 0.0 { 0.0 } else { (h - v) / (h + v) }
}

/// Returns the turns per step along `path`: a turn is a change of direction by more than
/// a few degrees between consecutive steps. Steps between cells with the same centre,
/// such as stairs in a [`Layered`](crate::topology::Layered) grid, have no direction:
/// they count as steps but never as turns.
fn turns<T: Topology>(topology: &T, path: &[CellId]) -> f64 {
    let steps: Vec<(f32, f32)> = path
        .windows(2)
        .map(|pair| delta(topology.cell_centre(pair[0]), topology.cell_centre(pair[1])))
        .collect();
    let planar: Vec<(f32, f32)> = steps
        .iter()
        .copied()
        .filter(|&(x, y)| x.hypot(y) > 0.0)
        .collect();
    let turns = planar
        .windows(2)
        .filter(|pair| {
            let ((ax, ay), (bx, by)) = (pair[0], pair[1]);
            let cos = ax.mul_add(bx, ay * by) / (ax.hypot(ay) * bx.hypot(by));
            cos < 0.995
        })
        .count();

    ratio(turns, steps.len())
}

/// Returns the vector from `a` to `b`.
fn delta(a: Point2, b: Point2) -> (f32, f32) {
    (b.x - a.x, b.y - a.y)
}
