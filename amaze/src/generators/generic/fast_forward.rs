//! Aldous-Broder with fast-forwarded excursions, after Tam, Dunson and Duan (2024).

use super::forest::next_unvisited;
use super::neighbours::random_neighbour;
use super::{CellStep, CellVisitor, MazeGenerator, rng_from, seeded_constructors};
use crate::prelude_alloc::*;
use crate::topology::{CellId, PassageGrid, Topology, component_labels};
use rand::RngExt;
use rand::rngs::StdRng;

/// Aldous-Broder whose walk skips its long excursions through the maze already carved
/// (Tam, Dunson and Duan, *Exact Sampling of Spanning Trees via Fast-forwarded Random
/// Walks*, 2024). Samples uniformly among all spanning trees, like Aldous-Broder.
///
/// Only the edge through which the walk first enters each cell shapes the maze, so once
/// the walk has wandered `patience` steps without finding a new cell, the next such edge
/// is drawn directly. From the current cell `x`, an excursion through the carved cells
/// `U` leaves through the edge `(j, l)`, `l` uncarved, with probability proportional to
/// `z_j`, where `z` solves `(D − A)_U z = e_x`: the graph Laplacian of the carved cells
/// with the uncarved ones held at zero. The system is symmetric positive definite, and
/// conjugate gradients solve it in about one sweep per cell of the carved region's
/// diameter.
///
/// The result is exact up to the solver's tolerance. On grids the jumps do not pay:
/// each one costs a solve over the whole carved region, while the walk it saves is
/// short. The paper targets graphs with bottlenecks, where Aldous-Broder and Wilson
/// stall.
///
/// # Examples
///
/// ```
/// use amaze::generators::{FastForwardAldousBroder, MazeGenerator};
/// use amaze::topology::{SquareTopology, Topology};
///
/// let maze = FastForwardAldousBroder::new(4).generate(SquareTopology::new(12, 8));
/// let passages: usize = (0..96).map(|c| maze.open_neighbours(c).count()).sum();
/// assert_eq!(passages / 2, 95);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FastForwardAldousBroder {
    /// Seed of the random number generator.
    seed: u64,
}

seeded_constructors!(FastForwardAldousBroder);

impl MazeGenerator for FastForwardAldousBroder {
    fn carve<T: Topology, V: CellVisitor>(&self, grid: &mut PassageGrid<T>, visitor: &mut V) {
        let cell_count = grid.topology().cell_count();
        if cell_count == 0 {
            return;
        }

        let mut rng = rng_from(self.seed);
        let (labels, _) = component_labels(grid.topology());
        let mut walk = Walk {
            visited: vec![false; cell_count],
            labels,
            buffer: Vec::new(),
        };
        let mut scan = 0;
        let mut start = rng.random_range(0..cell_count);

        loop {
            walk.cover(grid, start, &mut rng, visitor);

            match next_unvisited(&walk.visited, &mut scan) {
                Some(next) => start = next,
                None => break,
            }
        }
    }

    fn name(&self) -> &'static str {
        "fast-forward-aldous-broder"
    }

    fn description(&self) -> &'static str {
        "Aldous-Broder that jumps over excursions through carved cells; uniform spanning trees"
    }
}

/// Steps the walk takes without finding a new cell, per cell of its component, before it
/// jumps.
const PATIENCE_PER_CELL: usize = 1;

/// Absolute residual at which conjugate gradients stop.
const TOLERANCE: f64 = 1e-12;

/// State of the walk.
struct Walk {
    /// Whether each cell is part of the maze.
    visited: Vec<bool>,
    /// Connected component of each cell.
    labels: Vec<usize>,
    /// Scratch space for neighbour selection.
    buffer: Vec<CellId>,
}

impl Walk {
    /// Walks from `start` until its component is covered, opening the passage into every
    /// cell on its first visit, and jumping to the next first entry when the walk dawdles.
    fn cover<T: Topology, V: CellVisitor>(
        &mut self,
        grid: &mut PassageGrid<T>,
        start: CellId,
        rng: &mut StdRng,
        visitor: &mut V,
    ) {
        let label = self.labels[start];
        let size = self.labels.iter().filter(|&&l| l == label).count();
        let patience = PATIENCE_PER_CELL * size;
        // Only the uncarved cells count: a restart may begin in a partly carved component.
        let uncarved = self
            .labels
            .iter()
            .zip(&self.visited)
            .filter(|&(&l, &v)| l == label && !v)
            .count();
        let (mut current, mut remaining, mut idle) = (start, uncarved - 1, 0);
        self.visited[current] = true;
        visitor.on_step(CellStep::Visit { cell: current });

        while remaining > 0 {
            let next = if idle >= patience {
                // No carved cell can open a passage out: leave the rest to a new tree.
                let Some(edge) = self.jump(grid, current, rng) else {
                    break;
                };

                edge
            } else {
                let Some(next) = random_neighbour(grid.topology(), current, rng, &mut self.buffer)
                else {
                    break;
                };
                // A passage that would cross an open diagonal cannot be opened; stay.
                if !self.visited[next] && !grid.can_open_between(current, next) {
                    idle += 1;
                    continue;
                }

                (current, next)
            };

            let (from, to) = next;
            if self.visited[to] {
                idle += 1;
            } else {
                self.visited[to] = true;
                remaining -= 1;
                idle = 0;
                grid.open_passage(from, to);
                visitor.on_step(CellStep::Carve { from, to });
                visitor.on_step(CellStep::Visit { cell: to });
            }

            current = to;
        }
    }

    /// Draws the edge through which a walk from `current` first leaves the carved cells of
    /// its component, without walking; `None` when no carved cell can open a passage to an
    /// uncarved one.
    fn jump<T: Topology>(
        &self,
        grid: &PassageGrid<T>,
        current: CellId,
        rng: &mut StdRng,
    ) -> Option<(CellId, CellId)> {
        let topology = grid.topology();
        let label = self.labels[current];
        let carved: Vec<CellId> = (0..self.visited.len())
            .filter(|&c| self.visited[c] && self.labels[c] == label)
            .collect();
        let mut index = vec![usize::MAX; self.visited.len()];
        for (i, &cell) in carved.iter().enumerate() {
            index[cell] = i;
        }

        let exits = |cell: CellId| {
            topology
                .neighbours(cell)
                .filter(move |&n| !self.visited[n] && grid.can_open_between(cell, n))
        };
        let system = Laplacian {
            neighbours: carved
                .iter()
                .map(|&c| {
                    topology
                        .neighbours(c)
                        .map(|n| index[n])
                        .filter(|&i| i != usize::MAX)
                        .collect()
                })
                .collect(),
            diagonal: carved
                .iter()
                .map(|&c| {
                    let inside = topology
                        .neighbours(c)
                        .filter(|&n| index[n] != usize::MAX)
                        .count();
                    to_f64(inside + exits(c).count())
                })
                .collect(),
        };
        let mut source = vec![0.0; carved.len()];
        source[index[current]] = 1.0;
        let z = system.solve(&source);

        let mut weights: Vec<f64> = carved
            .iter()
            .zip(&z)
            .map(|(&c, &z)| z.max(0.0) * to_f64(exits(c).count()))
            .collect();
        let total: f64 = weights.iter().sum();
        if !(total.is_finite() && total > 0.0) {
            // A solve that went wrong numerically: fall back to a uniform choice of exit.
            weights = carved.iter().map(|&c| to_f64(exits(c).count())).collect();
        }

        if !weights.iter().any(|&w| w > 0.0) {
            return None;
        }

        // Every positive weight has a factor `exits(c).count()`, so `from` has an exit.
        let from = carved[pick(&weights, rng)];
        let choices: Vec<CellId> = exits(from).collect();

        Some((from, choices[rng.random_range(0..choices.len())]))
    }
}

/// The Laplacian of the carved cells with the uncarved ones held at zero: `diagonal[i]`
/// counts cell `i`'s carved neighbours and its open ways out, `neighbours[i]` lists the
/// carved neighbours by index.
struct Laplacian {
    /// Carved neighbours of each carved cell, by index.
    neighbours: Vec<Vec<usize>>,
    /// Degree of each carved cell, without the passages it cannot open.
    diagonal: Vec<f64>,
}

impl Laplacian {
    /// Returns the product of the matrix with `x`.
    fn apply(&self, x: &[f64]) -> Vec<f64> {
        self.neighbours
            .iter()
            .zip(&self.diagonal)
            .enumerate()
            .map(|(i, (neighbours, &d))| d * x[i] - neighbours.iter().map(|&j| x[j]).sum::<f64>())
            .collect()
    }

    /// Solves `L z = b` with conjugate gradients.
    fn solve(&self, b: &[f64]) -> Vec<f64> {
        let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
        let mut z = vec![0.0; b.len()];
        let mut r = b.to_vec();
        let mut p = r.clone();
        let mut rr = dot(&r, &r);
        for _ in 0..4 * b.len() + 16 {
            if rr.sqrt() < TOLERANCE {
                break;
            }

            let lp = self.apply(&p);
            let curvature = dot(&p, &lp);
            if !(curvature.is_finite() && curvature > 0.0) {
                break;
            }

            let alpha = rr / curvature;
            for i in 0..z.len() {
                z[i] += alpha * p[i];
                r[i] -= alpha * lp[i];
            }

            let next = dot(&r, &r);
            for i in 0..p.len() {
                p[i] = r[i] + next / rr * p[i];
            }

            rr = next;
        }

        z
    }
}

/// Draws an index with probability proportional to its weight.
fn pick(weights: &[f64], rng: &mut StdRng) -> usize {
    let total: f64 = weights.iter().sum();
    let mut target = rng.random_range(0.0..total);
    for (i, &w) in weights.iter().enumerate() {
        if target < w {
            return i;
        }

        target -= w;
    }

    weights.iter().rposition(|&w| w > 0.0).unwrap_or(0)
}

/// Converts a count to a float.
#[expect(clippy::cast_precision_loss, reason = "neighbour counts are tiny")]
const fn to_f64(count: usize) -> f64 {
    count as f64
}
