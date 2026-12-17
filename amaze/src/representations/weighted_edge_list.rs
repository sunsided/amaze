//! Weighted passage lists of the square and hex wall grids.

use crate::grid_coord_2d::GridCoord2D;
use crate::prelude_alloc::*;
use crate::wall_cell::WallCell;

/// An open passage between two neighbouring cells with its cost, `from` sorting before
/// `to`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct WeightedEdgeOf<C> {
    pub from: C,
    pub to: C,
    pub weight: f32,
}

/// Every open passage of a wall grid with its cost, each listed once.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct WeightedEdgeListOf<C> {
    pub width: usize,
    pub height: usize,
    pub edges: Vec<WeightedEdgeOf<C>>,
}

/// A weighted passage of a [`Wall4Grid`](crate::wall4_grid::Wall4Grid).
pub type WeightedEdge = WeightedEdgeOf<GridCoord2D>;

/// Every weighted passage of a [`Wall4Grid`](crate::wall4_grid::Wall4Grid).
pub type WeightedEdgeList = WeightedEdgeListOf<GridCoord2D>;

impl<C: WallCell> WeightedEdgeListOf<C> {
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

    #[test]
    fn default_weights_are_one() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let list = WeightedEdgeList::from(&maze);
        assert!(list.edges.iter().all(|edge| edge.weight == 1.0));
    }

    #[test]
    fn custom_weight_fn_applied() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let list = WeightedEdgeList::from_wall_grid_with(&maze, |from, to| {
            (from.x + from.y + to.x + to.y) as f32 + 0.5
        });

        assert!(list.edges.iter().all(|edge| {
            edge.weight == (edge.from.x + edge.from.y + edge.to.x + edge.to.y) as f32 + 0.5
        }));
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
