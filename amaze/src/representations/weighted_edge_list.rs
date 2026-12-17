//! Weighted passage lists of the square and hex wall grids.

use crate::grid_coord_2d::GridCoord2D;
use crate::prelude_alloc::*;
use crate::wall_cell::WallCell;

/// An open passage between two neighbouring cells with its cost, `from` sorting before
/// `to`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct WeightedEdgeOf<C> {
    /// The end of the passage that sorts first.
    pub from: C,
    /// The end of the passage that sorts last.
    pub to: C,
    /// The cost to cross the passage in either direction.
    pub weight: f32,
}

/// Every open passage of a wall grid with its cost, each listed once.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct WeightedEdgeListOf<C> {
    /// The number of cells in a row of the source grid.
    pub width: usize,
    /// The number of rows of the source grid.
    pub height: usize,
    /// The open passages, in row-major order of their `from` cell. Each passage occurs once.
    pub edges: Vec<WeightedEdgeOf<C>>,
}

/// A weighted passage of a [`Wall4Grid`](crate::wall4_grid::Wall4Grid).
pub type WeightedEdge = WeightedEdgeOf<GridCoord2D>;

/// Every weighted passage of a [`Wall4Grid`](crate::wall4_grid::Wall4Grid).
pub type WeightedEdgeList = WeightedEdgeListOf<GridCoord2D>;

impl<C: WallCell> WeightedEdgeListOf<C> {
    /// Builds the list from the wall grid `value`. `weight_fn(from, to)` gives the cost of
    /// each passage, with `from` sorting before `to`.
    ///
    /// `weight_fn` is called once for each open passage.
    pub fn from_wall_grid_with<F>(value: &C::Grid, mut weight_fn: F) -> Self
    where
        F: FnMut(C, C) -> f32,
    {
        let mut edges = Vec::new();

        for from in C::cells(value) {
            for to in C::open_neighbors(value, from) {
                if from < to {
                    edges.push(WeightedEdgeOf {
                        from,
                        to,
                        weight: weight_fn(from, to),
                    });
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

impl<C> WeightedEdgeListOf<C> {
    /// Returns an iterator over the open passages, in the order of [`Self::edges`].
    #[inline]
    pub fn iter_edges(&self) -> impl Iterator<Item = &WeightedEdgeOf<C>> {
        self.edges.iter()
    }
}

impl<C: WallCell> From<&C::Grid> for WeightedEdgeListOf<C> {
    fn from(value: &C::Grid) -> Self {
        Self::from_wall_grid_with(value, |_, _| 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generators::RecursiveBacktracker4;
    use crate::representations::EdgeList;

    /// Returns the test cost of the passage from `from` to `to`: the sum of the coordinates
    /// plus 0.5.
    ///
    /// The sum is small, so it converts to `f32` without loss.
    fn coord_weight(from: GridCoord2D, to: GridCoord2D) -> f32 {
        f32::from(u16::try_from(from.x + from.y + to.x + to.y).unwrap()) + 0.5
    }

    #[expect(
        clippy::float_cmp,
        reason = "the default weight is the literal 1.0, stored without arithmetic"
    )]
    #[test]
    fn default_weights_are_one() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let list = WeightedEdgeList::from(&maze);
        assert!(list.edges.iter().all(|edge| edge.weight == 1.0));
    }

    #[expect(
        clippy::float_cmp,
        reason = "both sides run the same f32 operations on the same small integers, so they are bit-identical"
    )]
    #[test]
    fn custom_weight_fn_applied() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let list = WeightedEdgeList::from_wall_grid_with(&maze, coord_weight);

        assert!(
            list.edges
                .iter()
                .all(|edge| edge.weight == coord_weight(edge.from, edge.to))
        );
    }

    #[test]
    fn edge_count_matches_unweighted() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let weighted = WeightedEdgeList::from(&maze);
        let unweighted = EdgeList::from(&maze);

        assert_eq!(weighted.edges.len(), unweighted.edges.len());
    }

    #[test]
    fn iter_edges_yields_all() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let list = WeightedEdgeList::from(&maze);

        let from_iter: Vec<_> = list.iter_edges().copied().collect();
        assert_eq!(from_iter, list.edges);
    }
}
