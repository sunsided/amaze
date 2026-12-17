//! The square maze grid: each cell stores which of its four walls are open.

use crate::collections::VecDeque;
use crate::direction4::Direction4;
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D, LinearizeCoords2D};
use crate::prelude_alloc::*;
use crate::room4::Wall4;
use crate::room4_list::{Room4List, RoomIndex};
use crate::stats::MazeStats;
use core::ops::{Index, IndexMut};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(try_from = "RawWall4Grid")
)]
/// A square maze as a grid of cells, each with up to four walls.
///
/// A new grid has every wall closed; generators open passages with
/// [`Wall4Grid::remove_wall_between`]. That method keeps the walls of two neighbours in
/// agreement.
pub struct Wall4Grid {
    /// The number of columns.
    width: usize,
    /// The number of rows.
    height: usize,
    /// The walls of each cell, row by row. Always `width × height` entries.
    walls: Vec<Wall4>,
}

/// A [`Wall4Grid`] as read by serde, before its wall count is checked.
#[cfg(feature = "serde")]
#[derive(serde::Deserialize)]
struct RawWall4Grid {
    /// The width in cells.
    width: usize,
    /// The height in cells.
    height: usize,
    /// The walls of each cell, row by row.
    walls: Vec<Wall4>,
}

#[cfg(feature = "serde")]
impl TryFrom<RawWall4Grid> for Wall4Grid {
    type Error = &'static str;

    fn try_from(raw: RawWall4Grid) -> Result<Self, Self::Error> {
        Self::from_walls(raw.width, raw.height, raw.walls)
            .ok_or("the wall count does not match width × height")
    }
}

impl Wall4Grid {
    /// Creates a grid of `width` × `height` cells with every wall closed.
    ///
    /// # Panics
    ///
    /// Panics if `width × height` overflows `usize`.
    #[must_use]
    pub fn new(width: usize, height: usize) -> Self {
        let cells = width.checked_mul(height).expect("the grid size overflows");
        Self {
            width,
            height,
            walls: vec![Wall4::ALL; cells],
        }
    }

    /// Builds a grid from its walls, row by row, or `None` when there are not
    /// `width × height` of them.
    #[cfg(any(feature = "serde", feature = "binary-format", feature = "json-format"))]
    pub(crate) fn from_walls(width: usize, height: usize, walls: Vec<Wall4>) -> Option<Self> {
        (width.checked_mul(height) == Some(walls.len())).then_some(Self {
            width,
            height,
            walls,
        })
    }

    /// Returns the walls of the cell at `coords`, or `None` if `coords` is outside the grid.
    #[must_use]
    pub fn get(&self, coords: GridCoord2D) -> Option<&Wall4> {
        if coords.x >= self.width || coords.y >= self.height {
            return None;
        }
        Some(&self[coords])
    }

    /// Returns the walls of the cell at `coords` for change, or `None` if `coords` is outside
    /// the grid.
    ///
    /// A change here does not update the neighbour, so the walls of two neighbours can stop
    /// to agree.
    pub fn get_mut(&mut self, coords: GridCoord2D) -> Option<&mut Wall4> {
        if coords.x >= self.width || coords.y >= self.height {
            return None;
        }
        Some(&mut self[coords])
    }

    /// Opens the passage between the neighbours `current` and `selected`, on both sides.
    ///
    /// # Panics
    ///
    /// Panics if the two cells are not orthogonal neighbours, or if one of them is outside
    /// the grid.
    pub fn remove_wall_between(&mut self, current: GridCoord2D, selected: GridCoord2D) {
        let dx = current.x.abs_diff(selected.x);
        let dy = current.y.abs_diff(selected.y);
        assert!(
            (dx == 1 && dy == 0) || (dy == 1 && dx == 0),
            "Cells are not adjacent: {current:?}, {selected:?}"
        );

        let cur = self.linearize_coords(current);
        let sel = self.linearize_coords(selected);

        if current.x > selected.x {
            self.walls[sel] -= Wall4::EAST;
            self.walls[cur] -= Wall4::WEST;
        } else if current.x < selected.x {
            self.walls[sel] -= Wall4::WEST;
            self.walls[cur] -= Wall4::EAST;
        }

        if current.y > selected.y {
            self.walls[sel] -= Wall4::SOUTH;
            self.walls[cur] -= Wall4::NORTH;
        } else if current.y < selected.y {
            self.walls[sel] -= Wall4::NORTH;
            self.walls[cur] -= Wall4::SOUTH;
        }
    }

    /// Returns the number of columns.
    #[must_use]
    pub fn width(&self) -> usize {
        self.width
    }

    /// Returns the number of rows.
    #[must_use]
    pub fn height(&self) -> usize {
        self.height
    }

    /// Returns every cell coordinate of the grid, row by row.
    pub fn coords(&self) -> impl Iterator<Item = GridCoord2D> + '_ {
        (0..self.height).flat_map(move |y| (0..self.width).map(move |x| GridCoord2D::new(x, y)))
    }

    /// Returns the neighbours of `cell` that lie in the grid, walls or not.
    ///
    /// The order is north, east, south, west.
    pub fn neighbors(&self, cell: GridCoord2D) -> impl Iterator<Item = GridCoord2D> + '_ {
        let mut out = [None, None, None, None];
        let mut n = 0;
        if let Some(c) = cell.up().filter(|c| c.y < self.height) {
            out[n] = Some(c);
            n += 1;
        }
        if let Some(c) = cell.right().filter(|c| c.x < self.width) {
            out[n] = Some(c);
            n += 1;
        }
        if let Some(c) = cell.down().filter(|c| c.y < self.height) {
            out[n] = Some(c);
            n += 1;
        }
        if let Some(c) = cell.left().filter(|c| c.x < self.width) {
            out[n] = Some(c);
        }
        out.into_iter().flatten()
    }

    /// Returns the neighbours of `cell` that no wall separates from it.
    ///
    /// The order is north, east, south, west. Returns nothing if `cell` is outside the grid.
    pub fn open_neighbors(&self, cell: GridCoord2D) -> impl Iterator<Item = GridCoord2D> + '_ {
        let mut out = [None, None, None, None];
        let mut n = 0;
        if let Some(walls) = self.get(cell) {
            if !walls.contains(Direction4::NORTH) {
                if let Some(c) = cell.up().filter(|c| c.y < self.height) {
                    out[n] = Some(c);
                    n += 1;
                }
            }
            if !walls.contains(Direction4::EAST) {
                if let Some(c) = cell.right().filter(|c| c.x < self.width) {
                    out[n] = Some(c);
                    n += 1;
                }
            }
            if !walls.contains(Direction4::SOUTH) {
                if let Some(c) = cell.down().filter(|c| c.y < self.height) {
                    out[n] = Some(c);
                    n += 1;
                }
            }
            if !walls.contains(Direction4::WEST) {
                if let Some(c) = cell.left().filter(|c| c.x < self.width) {
                    out[n] = Some(c);
                }
            }
        }
        out.into_iter().flatten()
    }

    /// Converts the grid to a [`Room4List`] with one room per cell, row by row.
    ///
    /// Each open side of a cell becomes a link to the room of the neighbour. `tag_fn` gives
    /// the tag of the room of each cell.
    ///
    /// # Panics
    ///
    /// Does not panic: room index `0` is always valid, and every room that the method
    /// looks up was pushed before.
    pub fn to_room_list<Tag, F>(&self, tag_fn: F) -> Room4List<Tag>
    where
        F: Fn(GridCoord2D) -> Tag,
    {
        let mut list = Room4List::default();
        let mut index_of_cell =
            vec![RoomIndex::from(0).expect("0 is valid"); self.width * self.height];

        for cell in self.coords() {
            let index = list.push_default(tag_fn(cell));
            index_of_cell[self.linearize_coords(cell)] = index;
        }

        for cell in self.coords() {
            let idx = index_of_cell[self.linearize_coords(cell)];
            let doors = !self[cell];
            let room = list.get_mut(idx).expect("new room index must exist");
            if doors.contains(Direction4::NORTH) {
                if let Some(n) = cell.up().filter(|c| c.y < self.height) {
                    room.set_north(index_of_cell[self.linearize_coords(n)]);
                }
            }
            if doors.contains(Direction4::EAST) {
                if let Some(e) = cell.right().filter(|c| c.x < self.width) {
                    room.set_east(index_of_cell[self.linearize_coords(e)]);
                }
            }
            if doors.contains(Direction4::SOUTH) {
                if let Some(s) = cell.down().filter(|c| c.y < self.height) {
                    room.set_south(index_of_cell[self.linearize_coords(s)]);
                }
            }
            if doors.contains(Direction4::WEST) {
                if let Some(w) = cell.left().filter(|c| c.x < self.width) {
                    room.set_west(index_of_cell[self.linearize_coords(w)]);
                }
            }
        }

        list
    }

    /// Computes the statistics of this maze.
    #[must_use]
    pub fn stats(&self) -> MazeStats {
        MazeStats::from_grid(self)
    }

    /// Returns the passage distance from `start` to every cell, row by row.
    ///
    /// A cell that no passage connects to `start` gets `None`. If `start` is outside the
    /// grid, every cell gets `None`.
    pub(crate) fn bfs_distances(&self, start: GridCoord2D) -> Vec<Option<usize>> {
        let mut dist = vec![None; self.width * self.height];
        if self.get(start).is_none() {
            return dist;
        }

        let mut q = VecDeque::new();
        dist[self.linearize_coords(start)] = Some(0);
        q.push_back(start);

        while let Some(cell) = q.pop_front() {
            let base = dist[self.linearize_coords(cell)].unwrap_or(0);
            for n in self.open_neighbors(cell) {
                let idx = self.linearize_coords(n);
                if dist[idx].is_none() {
                    dist[idx] = Some(base + 1);
                    q.push_back(n);
                }
            }
        }

        dist
    }
}

impl From<&Wall4Grid> for Room4List<()> {
    fn from(value: &Wall4Grid) -> Self {
        value.to_room_list(|_| ())
    }
}

impl GetCoordinateBounds2D for Wall4Grid {
    #[inline]
    fn width(&self) -> usize {
        self.width()
    }

    #[inline]
    fn height(&self) -> usize {
        self.height()
    }
}

impl Index<GridCoord2D> for Wall4Grid {
    type Output = Wall4;

    fn index(&self, index: GridCoord2D) -> &Self::Output {
        let index = self.linearize_coords(index);
        &self.walls[index]
    }
}

impl IndexMut<GridCoord2D> for Wall4Grid {
    fn index_mut(&mut self, index: GridCoord2D) -> &mut Self::Output {
        let index = self.linearize_coords(index);
        &mut self.walls[index]
    }
}
