//! Undirected passage lists of the hex wall grid.

use super::edge_list::{EdgeListOf, EdgeOf};
use crate::hex_coord::HexCoord;
#[cfg(all(test, feature = "generator-hex-recursive-backtracker"))]
use crate::wall6_grid::Wall6Grid;

/// An open passage of a [`Wall6Grid`](crate::wall6_grid::Wall6Grid).
pub type HexEdge = EdgeOf<HexCoord>;

/// Every open passage of a [`Wall6Grid`](crate::wall6_grid::Wall6Grid).
pub type HexEdgeList = EdgeListOf<HexCoord>;

#[cfg(all(test, feature = "generator-hex-recursive-backtracker"))]
mod tests {
    use super::*;
    use crate::collections::HashSet;
    use crate::generators::RecursiveBacktracker6;

    /// Returns a seeded 5 × 5 hex maze, the same for every call.
    fn make_hex_maze() -> Wall6Grid {
        RecursiveBacktracker6::new_from_seed(42).generate(5, 5)
    }

    #[test]
    fn edge_count_matches_door_count() {
        let maze = make_hex_maze();
        let list = HexEdgeList::from(&maze);

        let directed_door_count: usize = maze
            .coords()
            .map(|coord| maze.open_neighbors(coord).count())
            .sum();

        assert_eq!(list.edges.len() * 2, directed_door_count);
    }

    #[test]
    fn edges_are_deduplicated() {
        let maze = make_hex_maze();
        let list = HexEdgeList::from(&maze);

        let mut seen = HashSet::new();
        for edge in &list.edges {
            assert!(edge.from < edge.to);
            assert!(seen.insert((edge.from, edge.to)));
        }
    }

    #[test]
    fn empty_grid_produces_empty_edge_list() {
        let maze = RecursiveBacktracker6::new_from_seed(42).generate(0, 0);
        let list = HexEdgeList::from(&maze);

        assert_eq!(list.width, 0);
        assert_eq!(list.height, 0);
        assert_eq!(list.edges, [] as [HexEdge; 0]);
    }

    #[test]
    fn iter_edges_yields_all() {
        let maze = make_hex_maze();
        let list = HexEdgeList::from(&maze);

        let from_iter: Vec<_> = list.iter_edges().copied().collect();
        assert_eq!(from_iter, list.edges);
    }

    #[test]
    fn width_height_preserved() {
        let maze = make_hex_maze();
        let list = HexEdgeList::from(&maze);

        assert_eq!(list.width, maze.width());
        assert_eq!(list.height, maze.height());
    }
}

#[cfg(all(
    test,
    feature = "petgraph",
    feature = "generator-hex-recursive-backtracker"
))]
mod petgraph_tests {
    use super::*;
    use crate::collections::HashSet;
    use crate::generators::RecursiveBacktracker6;
    use petgraph::algo::astar;
    use petgraph::visit::{
        Bfs, EdgeCount, EdgeRef, IntoEdgeReferences, IntoEdges, IntoNeighbors, IntoNodeIdentifiers,
        NodeCount, VisitMap, Visitable,
    };

    /// Returns a seeded 5 × 5 hex maze, the same for every call.
    fn make_hex_maze() -> Wall6Grid {
        RecursiveBacktracker6::new_from_seed(42).generate(5, 5)
    }

    #[test]
    fn node_count_matches_grid_cells() {
        let maze = make_hex_maze();
        let list = HexEdgeList::from(&maze);
        assert_eq!(list.node_count(), maze.width() * maze.height());
    }

    #[test]
    fn edge_count_matches_edges_len() {
        let maze = make_hex_maze();
        let list = HexEdgeList::from(&maze);
        assert_eq!(list.edge_count(), list.edges.len());
    }

    #[test]
    fn node_identifiers_enumerates_all_cells() {
        let maze = make_hex_maze();
        let list = HexEdgeList::from(&maze);

        let nodes: Vec<_> = (&list).node_identifiers().collect();
        let unique: HashSet<_> = nodes.iter().copied().collect();
        assert_eq!(nodes.len(), maze.width() * maze.height());
        assert_eq!(unique.len(), nodes.len());
    }

    #[test]
    fn neighbors_returns_open_connections() {
        let maze = make_hex_maze();
        let list = HexEdgeList::from(&maze);

        for coord in maze.coords() {
            let expected: HashSet<_> = maze.open_neighbors(coord).collect();
            let actual: HashSet<_> = (&list).neighbors(coord).collect();
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn edges_returns_incident_edges() {
        let maze = make_hex_maze();
        let list = HexEdgeList::from(&maze);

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
        let maze = make_hex_maze();
        let list = HexEdgeList::from(&maze);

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
        let maze = make_hex_maze();
        let list = HexEdgeList::from(&maze);
        let node = maze.coords().next().unwrap_or(HexCoord::new(0, 0));

        let mut map = list.visit_map();
        assert!(map.visit(node));
        assert!(map.is_visited(&node));
        assert!(!map.visit(node));

        list.reset_map(&mut map);
        assert!(!map.is_visited(&node));
    }

    #[test]
    fn bfs_traversal_visits_all_reachable() {
        let maze = make_hex_maze();
        let list = HexEdgeList::from(&maze);
        let start = HexCoord::new(0, 0);

        let mut bfs = Bfs::new(&list, start);
        let mut visited = HashSet::new();
        while let Some(node) = bfs.next(&list) {
            visited.insert(node);
        }

        assert_eq!(visited.len(), maze.width() * maze.height());
    }

    #[test]
    fn astar_finds_path() {
        let maze = make_hex_maze();
        let list = HexEdgeList::from(&maze);
        let start = HexCoord::new(0, 0);
        let goal = HexCoord::new(
            isize::try_from(maze.width() - 1).unwrap(),
            isize::try_from(maze.height() - 1).unwrap(),
        );

        let path = astar(&list, start, |node| node == goal, |_| 1usize, |_| 0usize);
        assert!(path.is_some());

        let (_, nodes) = path.unwrap();
        assert_eq!(nodes.first().copied(), Some(start));
        assert_eq!(nodes.last().copied(), Some(goal));
    }
}
