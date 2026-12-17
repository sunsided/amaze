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

    /// Returns a seeded 5 × 5 hex maze, the same for every call.
    fn make_hex_maze() -> Wall6Grid {
        RecursiveBacktracker6::new_from_seed(42).generate(5, 5)
    }

    /// Returns the test cost of the passage from `from` to `to`: the sum of the coordinates
    /// plus 0.5.
    ///
    /// The sum is small, so it converts to `f32` without loss.
    fn coord_weight(from: HexCoord, to: HexCoord) -> f32 {
        f32::from(i16::try_from(from.q + from.r + to.q + to.r).unwrap()) + 0.5
    }

    #[expect(
        clippy::float_cmp,
        reason = "the default weight is the literal 1.0, stored without arithmetic"
    )]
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
        let list = WeightedHexAdjacencyList::from_wall_grid_with(&maze, coord_weight);

        for from in maze.coords() {
            for (to, weight) in list.neighbors(from) {
                assert_eq!(*weight, coord_weight(from, *to));
            }
        }
    }

    #[test]
    fn get_neighbors_returns_none_out_of_bounds() {
        let maze = make_hex_maze();
        let list = WeightedHexAdjacencyList::from(&maze);

        assert!(
            list.get_neighbors(HexCoord::new(isize::try_from(list.width).unwrap(), 0))
                .is_none()
        );
        assert!(
            list.get_neighbors(HexCoord::new(0, isize::try_from(list.height).unwrap()))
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
