//! Maze solving algorithms for [`Wall4Grid`].
//!
//! Solvers return a [`Path`] from start to end when one exists.

#[cfg(feature = "solver-astar")]
mod astar;
#[cfg(feature = "solver-bfs")]
mod bfs;
#[cfg(feature = "solver-dead-end")]
mod dead_end;
#[cfg(feature = "solver-dfs")]
mod dfs;
mod walkers;

use crate::grid_coord_2d::GridCoord2D;
use crate::path::Path;
use crate::wall4_grid::Wall4Grid;

#[cfg(feature = "solver-astar")]
pub use astar::AStarSolver;
#[cfg(feature = "solver-bfs")]
pub use bfs::BfsSolver;
#[cfg(feature = "solver-dead-end")]
pub use dead_end::DeadEndFillingSolver;
#[cfg(feature = "solver-dfs")]
pub use dfs::DfsSolver;
pub use walkers::{Hand, RandomDepthFirst, Tremaux, Walk, WallFollower};

pub trait MazeSolver {
    fn solve(&self, maze: &Wall4Grid, start: GridCoord2D, end: GridCoord2D) -> Option<Path>;
}

#[cfg(any(
    feature = "solver-astar",
    feature = "solver-bfs",
    feature = "solver-dead-end",
    feature = "solver-dfs"
))]
fn rebuild_path(
    parent: &[Option<GridCoord2D>],
    maze: &Wall4Grid,
    start: GridCoord2D,
    end: GridCoord2D,
) -> Option<Path> {
    use crate::grid_coord_2d::LinearizeCoords2D;
    let mut cur = end;
    let mut out = vec![end];

    while cur != start {
        let idx = maze.linearize_coords(cur);
        cur = parent.get(idx).copied().flatten()?;
        out.push(cur);
    }

    out.reverse();
    Some(Path::new(out))
}
