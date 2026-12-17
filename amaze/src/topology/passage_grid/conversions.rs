//! Conversions between [`PassageGrid`] and the grid-specific wall grids.
//!
//! These keep existing renderers, solvers and file formats working for mazes built on a
//! [`PassageGrid`].

use super::PassageGrid;
use crate::prelude_alloc::*;
use crate::topology::{HexTopology, SquareTopology, Topology};
use crate::wall4_grid::Wall4Grid;
use crate::wall6_grid::Wall6Grid;

impl From<&PassageGrid<SquareTopology>> for Wall4Grid {
    fn from(grid: &PassageGrid<SquareTopology>) -> Self {
        let topology = *grid.topology();
        let mut walls = Self::new(topology.width(), topology.height());

        for (a, b) in forward_passages(grid) {
            walls.remove_wall_between(topology.coord(a), topology.coord(b));
        }

        walls
    }
}

impl From<&Wall4Grid> for PassageGrid<SquareTopology> {
    fn from(walls: &Wall4Grid) -> Self {
        let mut grid = Self::new(SquareTopology::new(walls.width(), walls.height()));

        for cell in grid.topology().cells() {
            let wall = walls[grid.topology().coord(cell)];
            for slot in 0..4 {
                if !wall.contains(SquareTopology::direction(slot)) {
                    grid.set_slot(cell, slot, true);
                }
            }
        }

        grid
    }
}

impl From<&PassageGrid<HexTopology>> for Wall6Grid {
    fn from(grid: &PassageGrid<HexTopology>) -> Self {
        let topology = *grid.topology();
        let mut walls = Self::new(topology.width(), topology.height());

        for (a, b) in forward_passages(grid) {
            walls.remove_wall_between(topology.coord(a), topology.coord(b));
        }

        walls
    }
}

impl From<&Wall6Grid> for PassageGrid<HexTopology> {
    fn from(walls: &Wall6Grid) -> Self {
        let mut grid = Self::new(HexTopology::new(walls.width(), walls.height()));

        for cell in grid.topology().cells() {
            let wall = walls[grid.topology().coord(cell)];
            for slot in 0..6 {
                if !wall.contains(HexTopology::direction(slot)) {
                    grid.set_slot(cell, slot, true);
                }
            }
        }

        grid
    }
}

#[cfg(feature = "representations")]
impl From<&PassageGrid<SquareTopology>> for crate::representations::PassabilityGrid {
    fn from(grid: &PassageGrid<SquareTopology>) -> Self {
        Self::from(&Wall4Grid::from(grid))
    }
}

/// Lists every open passage once, as `(a, b)` with `a < b`.
fn forward_passages<T: Topology>(grid: &PassageGrid<T>) -> Vec<(usize, usize)> {
    grid.topology()
        .cells()
        .flat_map(|a| grid.open_neighbours(a).map(move |b| (a, b)))
        .filter(|&(a, b)| a < b)
        .collect()
}
