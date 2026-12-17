//! Per-cell neighbour lists of the square and hex wall grids, with `petgraph` traversal.

use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use crate::prelude_alloc::*;
use crate::wall_cell::WallCell;
use core::ops::Index;

/// The open neighbours of every cell of a wall grid, row by row.
///
/// With the `petgraph` feature, it can be traversed with `petgraph`'s `Bfs`, `Dfs` and
/// other searches that only follow neighbours; each lookup takes constant time.
#[derive(Debug, Clone, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct AdjacencyListOf<C> {
    /// The number of cells in a row of the source grid.
    pub width: usize,
    /// The number of rows of the source grid.
    pub height: usize,
    /// The open neighbours of each cell, at the cell's row-major index.
    /// The length is `width × height`.
    pub neighbors: Vec<Vec<C>>,
}

/// The open neighbours of every cell of a [`Wall4Grid`](crate::wall4_grid::Wall4Grid).
pub type AdjacencyList = AdjacencyListOf<GridCoord2D>;

impl<C: WallCell> AdjacencyListOf<C> {
    /// Returns the cells that `coord` has an open passage to.
    ///
    /// # Panics
    ///
    /// Panics when `coord` is outside the grid. Use [`Self::get_neighbors`] to check first.
    pub fn neighbors(&self, coord: C) -> &[C] {
        &self.neighbors[coord.index(self.width, self.height)]
    }

    /// Returns the cells that `coord` has an open passage to, or `None` when `coord` is
    /// outside the grid.
    pub fn get_neighbors(&self, coord: C) -> Option<&[C]> {
        if !coord.within(self.width, self.height) {
            return None;
        }
        Some(self.neighbors(coord))
    }
}

impl GetCoordinateBounds2D for AdjacencyList {
    #[inline]
    fn width(&self) -> usize {
        self.width
    }

    #[inline]
    fn height(&self) -> usize {
        self.height
    }
}

impl<C: WallCell> Index<C> for AdjacencyListOf<C> {
    type Output = [C];

    fn index(&self, index: C) -> &Self::Output {
        self.neighbors(index)
    }
}

impl<C: WallCell> From<&C::Grid> for AdjacencyListOf<C> {
    fn from(value: &C::Grid) -> Self {
        let (width, height) = C::size(value);
        let mut neighbors = vec![Vec::new(); width * height];

        for cell in C::cells(value) {
            neighbors[cell.index(width, height)] = C::open_neighbors(value, cell).collect();
        }

        Self {
            width,
            height,
            neighbors,
        }
    }
}

#[cfg(feature = "petgraph")]
impl<C: WallCell> petgraph::visit::GraphBase for AdjacencyListOf<C> {
    type NodeId = C;
    /// A passage, named by the cells it joins in the order it was walked.
    type EdgeId = (C, C);
}

#[cfg(feature = "petgraph")]
impl<C: WallCell> petgraph::visit::NodeCount for AdjacencyListOf<C> {
    fn node_count(&self) -> usize {
        self.width * self.height
    }
}

#[cfg(feature = "petgraph")]
impl<C: WallCell> petgraph::visit::IntoNodeIdentifiers for &AdjacencyListOf<C> {
    type NodeIdentifiers = super::edge_list::NodeIdentifiers<C>;

    fn node_identifiers(self) -> Self::NodeIdentifiers {
        super::edge_list::NodeIdentifiers::new(self.width, self.height)
    }
}

#[cfg(feature = "petgraph")]
impl<'a, C: WallCell> petgraph::visit::IntoNeighbors for &'a AdjacencyListOf<C> {
    type Neighbors = core::iter::Copied<core::slice::Iter<'a, C>>;

    fn neighbors(self, a: Self::NodeId) -> Self::Neighbors {
        AdjacencyListOf::neighbors(self, a).iter().copied()
    }
}

#[cfg(feature = "petgraph")]
impl<C: WallCell> petgraph::visit::Visitable for AdjacencyListOf<C> {
    type Map = std::collections::HashSet<C>;

    fn visit_map(&self) -> Self::Map {
        std::collections::HashSet::with_capacity(self.width * self.height)
    }

    fn reset_map(&self, map: &mut Self::Map) {
        map.clear();
    }
}

#[cfg(all(test, feature = "petgraph"))]
mod petgraph_tests {
    use super::*;
    use crate::generators::RecursiveBacktracker4;
    use petgraph::visit::{Bfs, IntoNodeIdentifiers, NodeCount};

    #[test]
    fn bfs_visits_every_cell_of_a_perfect_maze() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let adjacency = AdjacencyList::from(&maze);

        let mut bfs = Bfs::new(&adjacency, GridCoord2D::new(0, 0));
        let mut visited = 0;
        while bfs.next(&adjacency).is_some() {
            visited += 1;
        }

        assert_eq!(visited, adjacency.node_count());
        assert_eq!((&adjacency).node_identifiers().count(), visited);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generators::RecursiveBacktracker4;

    #[test]
    fn adjacency_matches_grid_open_neighbors() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let adjacency = AdjacencyList::from(&maze);

        for coord in maze.coords() {
            assert_eq!(
                adjacency.neighbors(coord),
                maze.open_neighbors(coord).collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn get_neighbors_returns_none_out_of_bounds() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let adjacency = AdjacencyList::from(&maze);

        assert!(
            adjacency
                .get_neighbors(GridCoord2D::new(adjacency.width, 0))
                .is_none()
        );
        assert!(
            adjacency
                .get_neighbors(GridCoord2D::new(0, adjacency.height))
                .is_none()
        );
    }

    #[test]
    fn index_trait_matches_neighbors_method() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let adjacency = AdjacencyList::from(&maze);

        for coord in maze.coords() {
            assert_eq!(&adjacency[coord], adjacency.neighbors(coord));
        }
    }

    #[test]
    fn neighbor_symmetry() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let adjacency = AdjacencyList::from(&maze);

        for coord in maze.coords() {
            for neighbor in adjacency.neighbors(coord) {
                assert!(adjacency.neighbors(*neighbor).contains(&coord));
            }
        }
    }

    #[test]
    fn empty_grid_produces_empty_adjacency() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(0, 0);
        let adjacency = AdjacencyList::from(&maze);

        assert_eq!(adjacency.width, 0);
        assert_eq!(adjacency.height, 0);
        assert_eq!(adjacency.neighbors, [] as [Vec<GridCoord2D>; 0]);
    }
}
