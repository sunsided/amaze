//! Weighted per-cell neighbour lists of the square and hex wall grids.

use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use crate::prelude_alloc::*;
use crate::wall_cell::WallCell;
use core::ops::Index;

/// The open neighbours of every cell of a wall grid with the cost to reach each, row by
/// row.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct WeightedAdjacencyListOf<C> {
    /// The number of cells in a row of the source grid.
    pub width: usize,
    /// The number of rows of the source grid.
    pub height: usize,
    /// The open neighbours of each cell with the cost to reach them, at the cell's row-major
    /// index. The length is `width × height`.
    pub neighbors: Vec<Vec<(C, f32)>>,
}

/// The weighted open neighbours of every cell of a
/// [`Wall4Grid`](crate::wall4_grid::Wall4Grid).
pub type WeightedAdjacencyList = WeightedAdjacencyListOf<GridCoord2D>;

impl<C: WallCell> WeightedAdjacencyListOf<C> {
    /// Builds the list from the wall grid `value`. `weight_fn(from, to)` gives the cost of
    /// each step from a cell to an open neighbour.
    ///
    /// `weight_fn` is called once for each direction of each open passage.
    pub fn from_wall_grid_with<F>(value: &C::Grid, mut weight_fn: F) -> Self
    where
        F: FnMut(C, C) -> f32,
    {
        let (width, height) = C::size(value);
        let mut neighbors = vec![Vec::new(); width * height];

        for from in C::cells(value) {
            let weighted_neighbors = C::open_neighbors(value, from)
                .map(|to| (to, weight_fn(from, to)))
                .collect();

            neighbors[from.index(width, height)] = weighted_neighbors;
        }

        Self {
            width,
            height,
            neighbors,
        }
    }

    /// Returns the cells that `coord` has an open passage to, with the cost of each step.
    ///
    /// # Panics
    ///
    /// Panics when `coord` is outside the grid. Use [`Self::get_neighbors`] to check first.
    pub fn neighbors(&self, coord: C) -> &[(C, f32)] {
        &self.neighbors[coord.index(self.width, self.height)]
    }

    /// Returns the weighted neighbours of `coord`, or `None` when `coord` is outside the
    /// grid.
    pub fn get_neighbors(&self, coord: C) -> Option<&[(C, f32)]> {
        if !coord.within(self.width, self.height) {
            return None;
        }
        Some(self.neighbors(coord))
    }
}

impl GetCoordinateBounds2D for WeightedAdjacencyList {
    #[inline]
    fn width(&self) -> usize {
        self.width
    }

    #[inline]
    fn height(&self) -> usize {
        self.height
    }
}

impl<C: WallCell> Index<C> for WeightedAdjacencyListOf<C> {
    type Output = [(C, f32)];

    fn index(&self, index: C) -> &Self::Output {
        self.neighbors(index)
    }
}

impl<C: WallCell> From<&C::Grid> for WeightedAdjacencyListOf<C> {
    fn from(value: &C::Grid) -> Self {
        Self::from_wall_grid_with(value, |_, _| 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generators::RecursiveBacktracker4;
    use crate::representations::AdjacencyList;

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
        let list = WeightedAdjacencyList::from(&maze);

        assert!(
            list.neighbors
                .iter()
                .all(|neighbors| neighbors.iter().all(|(_, weight)| *weight == 1.0))
        );
    }

    #[test]
    fn custom_weight_fn_applied() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let list = WeightedAdjacencyList::from_wall_grid_with(&maze, coord_weight);

        for from in maze.coords() {
            for (to, weight) in list.neighbors(from) {
                assert_eq!(*weight, coord_weight(from, *to));
            }
        }
    }

    #[test]
    fn get_neighbors_returns_none_out_of_bounds() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let list = WeightedAdjacencyList::from(&maze);

        assert!(
            list.get_neighbors(GridCoord2D::new(list.width, 0))
                .is_none()
        );
        assert!(
            list.get_neighbors(GridCoord2D::new(0, list.height))
                .is_none()
        );
    }

    #[test]
    fn index_trait_matches_neighbors_method() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let list = WeightedAdjacencyList::from(&maze);

        for coord in maze.coords() {
            assert_eq!(&list[coord], list.neighbors(coord));
        }
    }

    #[test]
    fn neighbor_count_matches_unweighted() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let weighted = WeightedAdjacencyList::from(&maze);
        let unweighted = AdjacencyList::from(&maze);

        for coord in maze.coords() {
            assert_eq!(
                weighted.neighbors(coord).len(),
                unweighted.neighbors(coord).len()
            );
        }
    }
}
