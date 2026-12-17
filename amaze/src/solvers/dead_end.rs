//! Dead-end filling on a [`Wall4Grid`].

use crate::collections::{HashSet, VecDeque};
use crate::grid_coord_2d::{GridCoord2D, LinearizeCoords2D};
use crate::path::Path;
use crate::solvers::{MazeSolver, rebuild_path};
use crate::wall4_grid::Wall4Grid;

/// Finds a path by dead-end filling, then a breadth-first search of the cells that remain.
///
/// The filling removes every dead end except the start and the end, until only
/// corridors that lead somewhere stay. Loops survive the filling.
#[derive(Debug, Copy, Clone, Default)]
pub struct DeadEndFillingSolver;

impl MazeSolver for DeadEndFillingSolver {
    fn solve(&self, maze: &Wall4Grid, start: GridCoord2D, end: GridCoord2D) -> Option<Path> {
        if maze.get(start).is_none() || maze.get(end).is_none() {
            return None;
        }

        let mut degree = vec![0usize; maze.width() * maze.height()];
        for cell in maze.coords() {
            degree[maze.linearize_coords(cell)] = maze.open_neighbors(cell).count();
        }

        let mut removed: HashSet<GridCoord2D> = HashSet::new();
        let mut q = VecDeque::new();
        for cell in maze.coords() {
            let idx = maze.linearize_coords(cell);
            if cell != start && cell != end && degree[idx] <= 1 {
                q.push_back(cell);
            }
        }

        while let Some(cell) = q.pop_front() {
            if !removed.insert(cell) {
                continue;
            }

            for n in maze.open_neighbors(cell) {
                if removed.contains(&n) {
                    continue;
                }
                let idx = maze.linearize_coords(n);
                if degree[idx] > 0 {
                    degree[idx] -= 1;
                    if n != start && n != end && degree[idx] <= 1 {
                        q.push_back(n);
                    }
                }
            }
        }

        // Filling leaves the corridors that lead somewhere: loops stay, so search them.
        let cells = maze.width() * maze.height();
        let mut seen = vec![false; cells];
        let mut parent = vec![None; cells];
        let mut queue = VecDeque::from([start]);
        seen[maze.linearize_coords(start)] = true;

        while let Some(cell) = queue.pop_front() {
            if cell == end {
                return rebuild_path(&parent, maze, start, end);
            }

            for next in maze.open_neighbors(cell) {
                let idx = maze.linearize_coords(next);
                if !seen[idx] && !removed.contains(&next) {
                    seen[idx] = true;
                    parent[idx] = Some(cell);
                    queue.push_back(next);
                }
            }
        }

        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A maze with a loop that holds neither the start nor the end is solved, not walked forever.
    #[test]
    fn solves_a_maze_with_a_loop() {
        let mut maze = Wall4Grid::new(3, 2);
        let c = GridCoord2D::new;
        for (a, b) in [
            (c(1, 0), c(2, 0)),
            (c(2, 0), c(2, 1)),
            (c(2, 1), c(1, 1)),
            (c(1, 1), c(1, 0)),
            (c(1, 0), c(0, 0)),
            (c(0, 1), c(1, 1)),
        ] {
            maze.remove_wall_between(a, b);
        }

        let path = DeadEndFillingSolver
            .solve(&maze, c(2, 1), c(0, 0))
            .expect("a path");
        assert_eq!(path.length, 4);
    }
}
