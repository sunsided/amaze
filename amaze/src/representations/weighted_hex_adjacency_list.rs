//! Weighted per-cell neighbour lists of the hex wall grid.

use super::weighted_adjacency_list::WeightedAdjacencyListOf;
use crate::hex_coord::HexCoord;
#[cfg(all(test, feature = "generator-hex-recursive-backtracker"))]
use crate::wall6_grid::Wall6Grid;

/// The weighted open neighbours of every cell of a
/// [`Wall6Grid`](crate::wall6_grid::Wall6Grid).
pub type WeightedHexAdjacencyList = WeightedAdjacencyListOf<HexCoord>;

#[cfg(all(test, feature = "generator-hex-recursive-backtracker"))]
mod tests {
    use super::*;
    use crate::generators::RecursiveBacktracker6;
    use crate::representations::HexAdjacencyList;

    fn make_hex_maze() -> Wall6Grid {
        RecursiveBacktracker6::new_from_seed(42).generate(5, 5)
    }

    #[test]
    fn default_weights_are_one() {
        let list = WeightedHexAdjacencyList::from(&make_hex_maze());

        assert!(
            list.neighbors
                .iter()
                .all(|neighbors| neighbors.iter().all(|(_, weight)| *weight == 1.0))
        );
    }

    #[test]
    fn custom_weight_fn_applied() {
        let maze = make_hex_maze();
        let list = WeightedHexAdjacencyList::from_wall_grid_with(&maze, |from, to| {
            (from.q + from.r + to.q + to.r) as f32 + 0.5
        });

        for from in maze.coords() {
            for (to, weight) in list.neighbors(from) {
                assert_eq!(*weight, (from.q + from.r + to.q + to.r) as f32 + 0.5);
            }
        }
    }

    #[test]
    fn get_neighbors_returns_none_out_of_bounds() {
        let maze = make_hex_maze();
        let list = WeightedHexAdjacencyList::from(&maze);

        assert!(
            list.get_neighbors(HexCoord::new(list.width as isize, 0))
                .is_none()
        );
        assert!(
            list.get_neighbors(HexCoord::new(0, list.height as isize))
                .is_none()
        );
    }

    #[test]
    fn neighbor_count_matches_unweighted() {
        let maze = make_hex_maze();
        let weighted = WeightedHexAdjacencyList::from(&maze);
        let unweighted = HexAdjacencyList::from(&maze);

        for coord in maze.coords() {
            assert_eq!(
                weighted.neighbors(coord).len(),
                unweighted.neighbors(coord).len()
            );
        }
    }
}
