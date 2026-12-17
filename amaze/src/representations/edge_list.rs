//! Undirected passage lists of the square and hex wall grids, with `petgraph` traversal.

use crate::grid_coord_2d::GridCoord2D;
use crate::prelude_alloc::*;
use crate::wall_cell::WallCell;

/// An open passage between two neighbouring cells, `from` sorting before `to`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct EdgeOf<C> {
    /// The end of the passage that sorts first.
    pub from: C,
    /// The end of the passage that sorts last.
    pub to: C,
}

/// Every open passage of a wall grid, each listed once.
///
/// With the `petgraph` feature, it can be searched with `petgraph`. Each neighbour lookup
/// scans every edge, so a search takes time proportional to cells × edges: for large
/// mazes, search an [`AdjacencyList`](super::AdjacencyList) instead.
#[derive(Debug, Clone, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct EdgeListOf<C> {
    /// The number of cells in a row of the source grid.
    pub width: usize,
    /// The number of rows of the source grid.
    pub height: usize,
    /// The open passages, in row-major order of their `from` cell. Each passage occurs once.
    pub edges: Vec<EdgeOf<C>>,
}

/// An open passage of a [`Wall4Grid`](crate::wall4_grid::Wall4Grid).
pub type Edge = EdgeOf<GridCoord2D>;

/// Every open passage of a [`Wall4Grid`](crate::wall4_grid::Wall4Grid).
pub type EdgeList = EdgeListOf<GridCoord2D>;

impl<C> EdgeListOf<C> {
    /// Returns an iterator over the open passages, in the order of [`Self::edges`].
    #[inline]
    pub fn iter_edges(&self) -> impl Iterator<Item = &EdgeOf<C>> {
        self.edges.iter()
    }
}

impl<C: WallCell> From<&C::Grid> for EdgeListOf<C> {
    fn from(value: &C::Grid) -> Self {
        let mut edges = Vec::new();

        for from in C::cells(value) {
            for to in C::open_neighbors(value, from) {
                if from < to {
                    edges.push(EdgeOf { from, to });
                }
            }
        }

        let (width, height) = C::size(value);
        Self {
            width,
            height,
            edges,
        }
    }
}

/// One direction of an open passage, as `petgraph` sees it. The weight is always `()`.
#[cfg(feature = "petgraph")]
#[derive(Clone, Copy)]
pub struct PetgraphEdgeRef<C> {
    /// The cell that the passage starts from.
    source: C,
    /// The cell that the passage leads to.
    target: C,
    /// The index of the passage in [`EdgeListOf::edges`].
    edge_id: usize,
}

#[cfg(feature = "petgraph")]
impl<C: Copy> petgraph::visit::EdgeRef for PetgraphEdgeRef<C> {
    type NodeId = C;
    type EdgeId = usize;
    type Weight = ();

    fn source(&self) -> Self::NodeId {
        self.source
    }

    fn target(&self) -> Self::NodeId {
        self.target
    }

    fn weight(&self) -> &Self::Weight {
        static UNIT: () = ();
        &UNIT
    }

    fn id(&self) -> Self::EdgeId {
        self.edge_id
    }
}

/// Every cell of a grid, row by row, for `petgraph`.
#[cfg(feature = "petgraph")]
#[derive(Clone)]
pub struct NodeIdentifiers<C> {
    /// The number of cells in a row.
    width: usize,
    /// The row-major index of the next cell to yield.
    next: usize,
    /// The number of cells, `width × height`. The iterator stops at this index.
    total: usize,
    /// Binds the cell type, which the iterator does not store.
    cell: core::marker::PhantomData<C>,
}

#[cfg(feature = "petgraph")]
impl<C: WallCell> NodeIdentifiers<C> {
    /// Lists the cells of a grid `width` cells wide and `height` tall.
    pub(crate) fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            next: 0,
            total: width * height,
            cell: core::marker::PhantomData,
        }
    }
}

#[cfg(feature = "petgraph")]
impl<C: WallCell> Iterator for NodeIdentifiers<C> {
    type Item = C;

    fn next(&mut self) -> Option<Self::Item> {
        if self.next >= self.total {
            return None;
        }

        let index = self.next;
        self.next += 1;
        Some(C::from_index(index, self.width))
    }
}

/// Every open passage of an [`EdgeListOf`] once, from `from` to `to`, for `petgraph`.
#[cfg(feature = "petgraph")]
pub struct EdgeReferences<'a, C> {
    /// The remaining passages with their indices.
    iter: core::iter::Enumerate<core::slice::Iter<'a, EdgeOf<C>>>,
}

#[cfg(feature = "petgraph")]
impl<C: Copy> Iterator for EdgeReferences<'_, C> {
    type Item = PetgraphEdgeRef<C>;

    fn next(&mut self) -> Option<Self::Item> {
        self.iter.next().map(|(edge_id, edge)| PetgraphEdgeRef {
            source: edge.from,
            target: edge.to,
            edge_id,
        })
    }
}

#[cfg(feature = "petgraph")]
impl<C: WallCell> petgraph::visit::GraphBase for EdgeListOf<C> {
    type NodeId = C;
    type EdgeId = usize;
}

#[cfg(feature = "petgraph")]
impl<C: WallCell> petgraph::visit::Data for EdgeListOf<C> {
    type NodeWeight = ();
    type EdgeWeight = ();
}

#[cfg(feature = "petgraph")]
impl<C: WallCell> petgraph::visit::GraphProp for EdgeListOf<C> {
    type EdgeType = petgraph::Undirected;
}

#[cfg(feature = "petgraph")]
impl<C: WallCell> petgraph::visit::NodeCount for EdgeListOf<C> {
    fn node_count(&self) -> usize {
        self.width * self.height
    }
}

#[cfg(feature = "petgraph")]
impl<C: WallCell> petgraph::visit::EdgeCount for EdgeListOf<C> {
    fn edge_count(&self) -> usize {
        self.edges.len()
    }
}

#[cfg(feature = "petgraph")]
impl<C: WallCell> petgraph::visit::IntoNodeIdentifiers for &EdgeListOf<C> {
    type NodeIdentifiers = NodeIdentifiers<C>;

    fn node_identifiers(self) -> Self::NodeIdentifiers {
        NodeIdentifiers::new(self.width, self.height)
    }
}

#[cfg(feature = "petgraph")]
impl<C: WallCell> petgraph::visit::IntoNeighbors for &EdgeListOf<C> {
    type Neighbors = alloc::vec::IntoIter<C>;

    fn neighbors(self, a: Self::NodeId) -> Self::Neighbors {
        self.edges
            .iter()
            .filter_map(|edge| {
                if edge.from == a {
                    Some(edge.to)
                } else if edge.to == a {
                    Some(edge.from)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
            .into_iter()
    }
}

#[cfg(feature = "petgraph")]
impl<'a, C: WallCell> petgraph::visit::IntoEdgeReferences for &'a EdgeListOf<C> {
    type EdgeRef = PetgraphEdgeRef<C>;
    type EdgeReferences = EdgeReferences<'a, C>;

    fn edge_references(self) -> Self::EdgeReferences {
        EdgeReferences {
            iter: self.edges.iter().enumerate(),
        }
    }
}

#[cfg(feature = "petgraph")]
impl<C: WallCell> petgraph::visit::IntoEdges for &EdgeListOf<C> {
    type Edges = alloc::vec::IntoIter<PetgraphEdgeRef<C>>;

    fn edges(self, a: Self::NodeId) -> Self::Edges {
        self.edges
            .iter()
            .enumerate()
            .filter_map(|(edge_id, edge)| {
                if edge.from == a {
                    Some(PetgraphEdgeRef {
                        source: a,
                        target: edge.to,
                        edge_id,
                    })
                } else if edge.to == a {
                    Some(PetgraphEdgeRef {
                        source: a,
                        target: edge.from,
                        edge_id,
                    })
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
            .into_iter()
    }
}

#[cfg(feature = "petgraph")]
impl<C: WallCell> petgraph::visit::Visitable for EdgeListOf<C> {
    type Map = std::collections::HashSet<C>;

    fn visit_map(&self) -> Self::Map {
        std::collections::HashSet::with_capacity(self.width * self.height)
    }

    fn reset_map(&self, map: &mut Self::Map) {
        map.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collections::HashSet;
    use crate::generators::RecursiveBacktracker4;

    #[test]
    fn edge_count_matches_door_count() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let list = EdgeList::from(&maze);

        let directed_door_count: usize = maze
            .coords()
            .map(|coord| maze.open_neighbors(coord).count())
            .sum();

        assert_eq!(list.edges.len() * 2, directed_door_count);
    }

    #[test]
    fn edges_are_deduplicated() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let list = EdgeList::from(&maze);

        let mut seen = HashSet::new();
        for edge in &list.edges {
            assert!(edge.from < edge.to);
            assert!(seen.insert((edge.from, edge.to)));
        }
    }

    #[test]
    fn edges_connect_adjacent_cells_only() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let list = EdgeList::from(&maze);

        for edge in &list.edges {
            let dx = edge.from.x.abs_diff(edge.to.x);
            let dy = edge.from.y.abs_diff(edge.to.y);
            assert_eq!(dx + dy, 1);
        }
    }

    #[test]
    fn empty_grid_produces_empty_edge_list() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(0, 0);
        let list = EdgeList::from(&maze);

        assert_eq!(list.width, 0);
        assert_eq!(list.height, 0);
        assert_eq!(list.edges, [] as [Edge; 0]);
    }

    #[test]
    fn iter_edges_yields_all() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let list = EdgeList::from(&maze);

        let from_iter: Vec<_> = list.iter_edges().copied().collect();
        assert_eq!(from_iter, list.edges);
    }

    #[test]
    fn width_height_preserved() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let list = EdgeList::from(&maze);

        assert_eq!(list.width, maze.width());
        assert_eq!(list.height, maze.height());
    }
}

#[cfg(all(test, feature = "petgraph"))]
mod petgraph_tests {
    use super::*;
    use crate::collections::HashSet;
    use crate::generators::RecursiveBacktracker4;
    use petgraph::algo::astar;
    use petgraph::visit::{
        Bfs, EdgeCount, EdgeRef, IntoEdgeReferences, IntoEdges, IntoNeighbors, IntoNodeIdentifiers,
        NodeCount, VisitMap, Visitable,
    };

    #[test]
    fn node_count_matches_grid_cells() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let list = EdgeList::from(&maze);

        assert_eq!(list.node_count(), maze.width() * maze.height());
    }

    #[test]
    fn edge_count_matches_edges_len() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let list = EdgeList::from(&maze);

        assert_eq!(list.edge_count(), list.edges.len());
    }

    #[test]
    fn node_identifiers_enumerates_all_cells() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let list = EdgeList::from(&maze);

        let nodes: Vec<_> = (&list).node_identifiers().collect();
        let unique: HashSet<_> = nodes.iter().copied().collect();
        assert_eq!(nodes.len(), maze.width() * maze.height());
        assert_eq!(unique.len(), nodes.len());
    }

    #[test]
    fn neighbors_returns_open_connections() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let list = EdgeList::from(&maze);

        for coord in maze.coords() {
            let expected: HashSet<_> = maze.open_neighbors(coord).collect();
            let actual: HashSet<_> = (&list).neighbors(coord).collect();
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn edges_returns_incident_edges() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let list = EdgeList::from(&maze);

        for coord in maze.coords() {
            let expected: HashSet<_> = maze.open_neighbors(coord).collect();
            let incident: Vec<_> = (&list).edges(coord).collect();
            let actual: HashSet<_> = incident.iter().map(EdgeRef::target).collect();

            assert_eq!(incident.len(), expected.len());
            assert_eq!(actual, expected);
            assert!(incident.iter().all(|edge| edge.source() == coord));
        }
    }

    #[test]
    fn edge_references_enumerates_all() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let list = EdgeList::from(&maze);

        let refs: Vec<_> = (&list).edge_references().collect();
        assert_eq!(refs.len(), list.edges.len());

        for edge_ref in refs {
            let edge = &list.edges[edge_ref.id()];
            assert_eq!(edge_ref.source(), edge.from);
            assert_eq!(edge_ref.target(), edge.to);
        }
    }

    #[test]
    fn visitable_map_works() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let list = EdgeList::from(&maze);

        let mut map = list.visit_map();
        let node = maze.coords().next().unwrap_or(GridCoord2D::new(0, 0));
        assert!(map.visit(node));
        assert!(map.is_visited(&node));
        assert!(!map.visit(node));

        list.reset_map(&mut map);
        assert!(!map.is_visited(&node));
    }

    #[test]
    fn bfs_traversal_visits_all_reachable() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let list = EdgeList::from(&maze);
        let start = GridCoord2D::new(0, 0);

        let mut bfs = Bfs::new(&list, start);
        let mut visited = HashSet::new();
        while let Some(node) = bfs.next(&list) {
            visited.insert(node);
        }

        assert_eq!(visited.len(), maze.width() * maze.height());
    }

    #[test]
    fn astar_finds_path() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let list = EdgeList::from(&maze);
        let start = GridCoord2D::new(0, 0);
        let goal = GridCoord2D::new(maze.width() - 1, maze.height() - 1);

        let path = astar(&list, start, |node| node == goal, |_| 1usize, |_| 0usize);
        assert!(path.is_some());

        let (_, nodes) = path.unwrap();
        assert_eq!(nodes.first().copied(), Some(start));
        assert_eq!(nodes.last().copied(), Some(goal));
    }
}
