//! Per-cell neighbour lists of the hex wall grid.

use super::adjacency_list::AdjacencyListOf;
use crate::hex_coord::HexCoord;
#[cfg(all(test, feature = "generator-hex-recursive-backtracker"))]
use crate::wall6_grid::Wall6Grid;

/// The open neighbours of every cell of a [`Wall6Grid`](crate::wall6_grid::Wall6Grid).
pub type HexAdjacencyList = AdjacencyListOf<HexCoord>;

#[cfg(all(test, feature = "generator-hex-recursive-backtracker"))]
mod tests {
    use super::*;
    use crate::generators::RecursiveBacktracker6;

    /// Returns a seeded 5 × 5 hex maze, the same for every call.
    fn make_hex_maze() -> Wall6Grid {
        RecursiveBacktracker6::new_from_seed(42).generate(5, 5)
    }

    #[test]
    fn adjacency_matches_grid_open_neighbors() {
        let maze = make_hex_maze();
        let adjacency = HexAdjacencyList::from(&maze);

        for coord in maze.coords() {
            let expected: Vec<_> = maze.open_neighbors(coord).collect();
            assert_eq!(adjacency.neighbors(coord), expected);
        }
    }

    #[test]
    fn get_neighbors_returns_none_out_of_bounds() {
        let maze = make_hex_maze();
        let adjacency = HexAdjacencyList::from(&maze);

        assert!(
            adjacency
                .get_neighbors(HexCoord::new(isize::try_from(adjacency.width).unwrap(), 0))
                .is_none()
        );
        assert!(
            adjacency
                .get_neighbors(HexCoord::new(0, isize::try_from(adjacency.height).unwrap()))
                .is_none()
        );
        assert!(adjacency.get_neighbors(HexCoord::new(-1, 0)).is_none());
    }

    #[test]
    fn neighbor_symmetry() {
        let maze = make_hex_maze();
        let adjacency = HexAdjacencyList::from(&maze);

        for coord in maze.coords() {
            for neighbor in adjacency.neighbors(coord) {
                assert!(adjacency.neighbors(*neighbor).contains(&coord));
            }
        }
    }

    #[test]
    fn empty_grid_produces_empty_adjacency() {
        let maze = RecursiveBacktracker6::new_from_seed(42).generate(0, 0);
        let adjacency = HexAdjacencyList::from(&maze);

        assert_eq!(adjacency.width, 0);
        assert_eq!(adjacency.height, 0);
        assert_eq!(adjacency.neighbors, [] as [Vec<HexCoord>; 0]);
    }
}
