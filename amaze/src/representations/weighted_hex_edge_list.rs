//! Weighted passage lists of the hex wall grid.

use super::weighted_edge_list::{WeightedEdgeListOf, WeightedEdgeOf};
use crate::hex_coord::HexCoord;
#[cfg(all(test, feature = "generator-hex-recursive-backtracker"))]
use crate::wall6_grid::Wall6Grid;

/// A weighted passage of a [`Wall6Grid`](crate::wall6_grid::Wall6Grid).
pub type HexWeightedEdge = WeightedEdgeOf<HexCoord>;

/// Every weighted passage of a [`Wall6Grid`](crate::wall6_grid::Wall6Grid).
pub type WeightedHexEdgeList = WeightedEdgeListOf<HexCoord>;

#[cfg(all(test, feature = "generator-hex-recursive-backtracker"))]
mod tests {
    use super::*;
    use crate::generators::RecursiveBacktracker6;
    use crate::representations::HexEdgeList;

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
        let list = WeightedHexEdgeList::from(&make_hex_maze());
        assert!(list.edges.iter().all(|edge| edge.weight == 1.0));
    }

    #[expect(
        clippy::float_cmp,
        reason = "both sides run the same f32 operations on the same small integers, so they are bit-identical"
    )]
    #[test]
    fn custom_weight_fn_applied() {
        let maze = make_hex_maze();
        let list = WeightedHexEdgeList::from_wall_grid_with(&maze, coord_weight);

        assert!(
            list.edges
                .iter()
                .all(|edge| edge.weight == coord_weight(edge.from, edge.to))
        );
    }

    #[test]
    fn edge_count_matches_unweighted() {
        let maze = make_hex_maze();
        let weighted = WeightedHexEdgeList::from(&maze);
        let unweighted = HexEdgeList::from(&maze);

        assert_eq!(weighted.edges.len(), unweighted.edges.len());
    }

    #[test]
    fn iter_edges_yields_all() {
        let maze = make_hex_maze();
        let list = WeightedHexEdgeList::from(&maze);

        let from_iter: Vec<_> = list.iter_edges().copied().collect();
        assert_eq!(from_iter, list.edges);
    }
}
