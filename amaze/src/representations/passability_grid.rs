//! Grids of walkable and blocked cells, built from mazes, dungeons and cities.

use crate::city::CityGrid;
use crate::dungeon::DungeonGrid;
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D, LinearizeCoords2D};
use crate::prelude_alloc::*;
use crate::wall4_grid::Wall4Grid;
use core::ops::Index;

/// A grid of cells that are either passable or blocked, with an entrance and an exit.
///
/// A [`Wall4Grid`] maze of `w × h` cells becomes a grid of `(2w + 1) × (2h + 1)` cells: maze
/// cells sit at odd coordinates and walls and passages between them. Dungeons and cities
/// map tile for tile.
#[derive(Debug, Clone, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PassabilityGrid {
    /// The number of cells in a row.
    pub width: usize,
    /// The number of rows.
    pub height: usize,
    /// `true` for each passable cell, row by row. The length is `width × height`.
    pub cells: Vec<bool>,
    /// The `(x, y)` start position. Passable unless the grid has no passable cell.
    entrance: (usize, usize),
    /// The `(x, y)` goal position. Passable unless the grid has no passable cell.
    exit: (usize, usize),
}

impl PassabilityGrid {
    /// Returns `true` when the cell at `(x, y)` is passable. Cells outside the grid are not.
    #[must_use]
    pub fn is_passable(&self, x: usize, y: usize) -> bool {
        self.get(x, y).unwrap_or(false)
    }

    /// Returns whether the cell at `(x, y)` is passable, or `None` when it is outside the
    /// grid.
    #[must_use]
    pub fn get(&self, x: usize, y: usize) -> Option<bool> {
        if x >= self.width || y >= self.height {
            return None;
        }

        Some(self.cells[self.linearize_coords(GridCoord2D::new(x, y))])
    }

    /// Returns the `(x, y)` start position.
    #[must_use]
    pub fn entrance_position(&self) -> (usize, usize) {
        self.entrance
    }

    /// Returns the `(x, y)` goal position.
    #[must_use]
    pub fn exit_position(&self) -> (usize, usize) {
        self.exit
    }

    /// Moves the entrance to `(x, y)` when that cell is passable.
    ///
    /// Returns `false` and keeps the old entrance when the cell is blocked or outside the
    /// grid.
    pub fn set_entrance(&mut self, x: usize, y: usize) -> bool {
        if self.is_passable(x, y) {
            self.entrance = (x, y);
            true
        } else {
            false
        }
    }

    /// Moves the exit to `(x, y)` when that cell is passable.
    ///
    /// Returns `false` and keeps the old exit when the cell is blocked or outside the grid.
    pub fn set_exit(&mut self, x: usize, y: usize) -> bool {
        if self.is_passable(x, y) {
            self.exit = (x, y);
            true
        } else {
            false
        }
    }

    /// Returns the `(x, y)` position in the passability grid of the maze cell `coord`.
    #[inline]
    #[must_use]
    pub fn maze_to_passability(coord: GridCoord2D) -> (usize, usize) {
        (coord.x * 2 + 1, coord.y * 2 + 1)
    }

    /// Returns the maze cell at the passability position `(x, y)`, or `None` when the
    /// position is a wall or passage position (one coordinate even).
    #[must_use]
    pub fn passability_to_maze(x: usize, y: usize) -> Option<GridCoord2D> {
        if x % 2 == 1 && y % 2 == 1 {
            Some(GridCoord2D::new(x / 2, y / 2))
        } else {
            None
        }
    }

    /// Marks the cell at `(x, y)` as passable or blocked. The cell must be inside the grid.
    fn set_cell(&mut self, x: usize, y: usize, is_passable: bool) {
        let index = self.linearize_coords(GridCoord2D::new(x, y));
        self.cells[index] = is_passable;
    }
}

impl GetCoordinateBounds2D for PassabilityGrid {
    #[inline]
    fn width(&self) -> usize {
        self.width
    }

    #[inline]
    fn height(&self) -> usize {
        self.height
    }
}

impl Index<(usize, usize)> for PassabilityGrid {
    type Output = bool;

    fn index(&self, index: (usize, usize)) -> &Self::Output {
        let idx = self.linearize_coords(GridCoord2D::new(index.0, index.1));
        &self.cells[idx]
    }
}

impl From<&Wall4Grid> for PassabilityGrid {
    fn from(value: &Wall4Grid) -> Self {
        let width = value.width() * 2 + 1;
        let height = value.height() * 2 + 1;

        let mut grid = Self {
            width,
            height,
            cells: vec![false; width * height],
            entrance: if value.width() > 0 && value.height() > 0 {
                (1, 1)
            } else {
                (0, 0)
            },
            exit: if value.width() > 0 && value.height() > 0 {
                (width - 2, height - 2)
            } else {
                (0, 0)
            },
        };

        for cell in value.coords() {
            let (px, py) = Self::maze_to_passability(cell);
            grid.set_cell(px, py, true);

            for neighbor in value.open_neighbors(cell) {
                if neighbor.x > cell.x {
                    grid.set_cell(px + 1, py, true);
                } else if neighbor.x < cell.x {
                    grid.set_cell(px - 1, py, true);
                } else if neighbor.y > cell.y {
                    grid.set_cell(px, py + 1, true);
                } else {
                    grid.set_cell(px, py - 1, true);
                }
            }
        }

        grid
    }
}

impl From<&DungeonGrid> for PassabilityGrid {
    /// Convert a `DungeonGrid` to a `PassabilityGrid`.
    /// Floor tiles map directly to passable cells (1:1 mapping, no inflation).
    /// Entrance defaults to the first floor tile in row-major order (deterministic),
    /// exit to dungeon's explicit exit position (or last floor tile as fallback).
    fn from(dungeon: &DungeonGrid) -> Self {
        let width = dungeon.width();
        let height = dungeon.height();

        let mut cells = vec![false; width * height];

        // Mark floor tiles as passable
        for y in 0..height {
            for x in 0..width {
                let coord = GridCoord2D::new(x, y);
                if dungeon.is_floor(coord) {
                    cells[y * width + x] = true;
                }
            }
        }

        // Find first floor tile in row-major order for entrance (deterministic)
        let entrance = {
            let mut result = None;
            'outer: for y in 0..height {
                for x in 0..width {
                    let coord = GridCoord2D::new(x, y);
                    if dungeon.is_floor(coord) {
                        result = Some((x, y));
                        break 'outer;
                    }
                }
            }
            result.unwrap_or((0, 0))
        };

        // Use dungeon's exit position, or last floor tile in row-major order, or fallback to (0,0)
        let exit = dungeon.exit().map_or_else(
            || {
                let mut result = (0, 0);
                for y in 0..height {
                    for x in 0..width {
                        let coord = GridCoord2D::new(x, y);
                        if dungeon.is_floor(coord) {
                            result = (x, y);
                        }
                    }
                }
                result
            },
            |c| (c.x, c.y),
        );

        Self {
            width,
            height,
            cells,
            entrance,
            exit,
        }
    }
}

impl From<&CityGrid> for PassabilityGrid {
    /// Converts a city tile for tile: roads, sidewalks, parks and plazas are passable
    /// ([`crate::city::CityTile::is_walkable`]), buildings, water and walls are not. The
    /// entrance is the first walkable tile in row-major order and the exit the last; both
    /// are `(0, 0)` in a city without walkable tiles.
    fn from(city: &CityGrid) -> Self {
        let (width, height) = (city.width(), city.height());
        let cells: Vec<bool> = (0..width * height)
            .map(|i| {
                city.get(GridCoord2D::new(i % width, i / width))
                    .is_some_and(crate::city::CityTile::is_walkable)
            })
            .collect();
        let at = |i: usize| (i % width, i / width);
        let entrance = cells.iter().position(|&open| open).map_or((0, 0), at);
        let exit = cells.iter().rposition(|&open| open).map_or((0, 0), at);

        Self {
            width,
            height,
            cells,
            entrance,
            exit,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A city converts tile for tile: roads and sidewalks are passable, empty ground is
    /// not, and the entrance and exit are the first and last walkable tiles.
    #[test]
    fn city_walkable_tiles_are_passable() {
        use crate::city::{CityTile, RoadClass};

        let mut city = CityGrid::new(3, 2);
        city.set(GridCoord2D::new(1, 0), CityTile::Road(RoadClass::Street));
        city.set(GridCoord2D::new(2, 1), CityTile::Sidewalk);
        let grid = PassabilityGrid::from(&city);

        assert_eq!(
            (0..6)
                .map(|i| grid.is_passable(i % 3, i / 3))
                .collect::<Vec<_>>(),
            [false, true, false, false, false, true]
        );
        assert_eq!(grid.entrance_position(), (1, 0));
        assert_eq!(grid.exit_position(), (2, 1));
    }
    use crate::direction4::Direction4;
    use crate::generators::RecursiveBacktracker4;

    #[test]
    fn passability_uses_inflated_dimensions() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let passability = PassabilityGrid::from(&maze);

        assert_eq!(passability.width, 17);
        assert_eq!(passability.height, 17);
    }

    #[test]
    fn room_cells_are_passable() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let passability = PassabilityGrid::from(&maze);

        for cell in maze.coords() {
            let (x, y) = PassabilityGrid::maze_to_passability(cell);
            assert!(passability.is_passable(x, y));
            assert_eq!(PassabilityGrid::passability_to_maze(x, y), Some(cell));
        }
    }

    #[test]
    fn open_walls_map_to_passable_connections() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let passability = PassabilityGrid::from(&maze);

        for cell in maze.coords() {
            let (x, y) = PassabilityGrid::maze_to_passability(cell);
            let walls = maze[cell];

            if !walls.contains(Direction4::NORTH) {
                assert!(passability.is_passable(x, y - 1));
            }
            if !walls.contains(Direction4::EAST) {
                assert!(passability.is_passable(x + 1, y));
            }
            if !walls.contains(Direction4::SOUTH) {
                assert!(passability.is_passable(x, y + 1));
            }
            if !walls.contains(Direction4::WEST) {
                assert!(passability.is_passable(x - 1, y));
            }
        }
    }

    #[test]
    fn entrance_and_exit_defaults_and_updates() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let mut passability = PassabilityGrid::from(&maze);

        assert_eq!(passability.entrance_position(), (1, 1));
        assert_eq!(passability.exit_position(), (15, 15));

        assert!(passability.set_entrance(1, 1));
        assert!(passability.set_exit(15, 15));
        assert!(!passability.set_entrance(0, 0));
        assert!(!passability.set_exit(16, 16));
    }

    #[test]
    fn boundary_cells_are_walls() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let passability = PassabilityGrid::from(&maze);

        for x in 0..passability.width {
            assert!(!passability.is_passable(x, 0));
            assert!(!passability.is_passable(x, passability.height - 1));
        }
        for y in 0..passability.height {
            assert!(!passability.is_passable(0, y));
            assert!(!passability.is_passable(passability.width - 1, y));
        }
    }

    #[test]
    fn closed_walls_map_to_impassable() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let passability = PassabilityGrid::from(&maze);

        for cell in maze.coords() {
            let (x, y) = PassabilityGrid::maze_to_passability(cell);
            let walls = maze[cell];

            if walls.contains(Direction4::NORTH) {
                assert!(!passability.is_passable(x, y - 1));
            }
            if walls.contains(Direction4::EAST) {
                assert!(!passability.is_passable(x + 1, y));
            }
            if walls.contains(Direction4::SOUTH) {
                assert!(!passability.is_passable(x, y + 1));
            }
            if walls.contains(Direction4::WEST) {
                assert!(!passability.is_passable(x - 1, y));
            }
        }
    }

    #[test]
    fn get_returns_none_out_of_bounds() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let passability = PassabilityGrid::from(&maze);

        assert!(passability.get(passability.width, 0).is_none());
        assert!(passability.get(0, passability.height).is_none());
    }

    #[test]
    fn index_trait_matches_get() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let passability = PassabilityGrid::from(&maze);

        for y in 0..passability.height {
            for x in 0..passability.width {
                assert_eq!(passability[(x, y)], passability.get(x, y).unwrap());
            }
        }
    }

    #[test]
    fn coordinate_round_trip() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);

        for cell in maze.coords() {
            let (x, y) = PassabilityGrid::maze_to_passability(cell);
            assert_eq!(PassabilityGrid::passability_to_maze(x, y), Some(cell));
        }
    }

    #[test]
    fn passability_to_maze_returns_none_for_walls() {
        let maze = RecursiveBacktracker4::new_from_seed(7).generate(8, 8);
        let passability = PassabilityGrid::from(&maze);

        for y in 0..passability.height {
            for x in 0..passability.width {
                if x % 2 == 0 || y % 2 == 0 {
                    assert_eq!(PassabilityGrid::passability_to_maze(x, y), None);
                }
            }
        }
    }
}
