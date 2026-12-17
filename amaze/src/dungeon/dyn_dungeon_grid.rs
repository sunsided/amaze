//! A dungeon grid that grows on demand in signed world coordinates.
//!
//! [`DynDungeonGrid`] lets a walker move without bounds. It maps signed world
//! coordinates to the cells of an inner [`DungeonGrid`] and grows the inner
//! grid in chunks when a write falls outside it. [`DynDungeonGrid::finalize`]
//! trims the result to the floor content.

use crate::dungeon::{DungeonGrid, TileType};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};

/// Growth step in tiles when the grid expands on one side.
///
/// The grid grows by a multiple of this value, so that a walker that moves
/// one tile past the edge does not cause a reallocation on every step.
const EXPAND_CHUNK: isize = 16;

/// Inclusive rectangle in world coordinates.
#[derive(Debug, Clone, Copy)]
struct WorldRect {
    /// Smallest world x inside the rectangle.
    min_x: isize,
    /// Smallest world y inside the rectangle.
    min_y: isize,
    /// Largest world x inside the rectangle.
    max_x: isize,
    /// Largest world y inside the rectangle.
    max_y: isize,
}

impl WorldRect {
    /// Returns `true` if the world position is inside the rectangle.
    fn contains(&self, wx: isize, wy: isize) -> bool {
        wx >= self.min_x && wx <= self.max_x && wy >= self.min_y && wy <= self.max_y
    }
}

/// A dungeon grid in signed world coordinates that grows when needed.
///
/// World position `(0, 0)` starts at the center of the initial grid. The grid
/// keeps a bounding box of all floor tiles, which [`Self::finalize`] uses to
/// trim the output.
pub struct DynDungeonGrid {
    /// Tile storage. Its cell `(0, 0)` is at world position `origin`.
    inner: DungeonGrid,
    /// World x of inner cell `(0, 0)`. Gets smaller when the grid grows left.
    origin_x: isize,
    /// World y of inner cell `(0, 0)`. Gets smaller when the grid grows up.
    origin_y: isize,
    /// Smallest world x of a floor tile, or `isize::MAX` before the first floor.
    min_floor_x: isize,
    /// Smallest world y of a floor tile, or `isize::MAX` before the first floor.
    min_floor_y: isize,
    /// Largest world x of a floor tile, or `isize::MIN` before the first floor.
    max_floor_x: isize,
    /// Largest world y of a floor tile, or `isize::MIN` before the first floor.
    max_floor_y: isize,
    /// Exit in world coordinates. `None` until [`Self::set_exit_world`] is called.
    exit_world: Option<(isize, isize)>,
}

impl DynDungeonGrid {
    /// Creates an empty grid of the given initial size, centered on world `(0, 0)`.
    #[must_use]
    pub fn new(initial_width: usize, initial_height: usize) -> Self {
        let half_w = signed(initial_width) / 2;
        let half_h = signed(initial_height) / 2;

        Self {
            inner: DungeonGrid::new(initial_width, initial_height),
            origin_x: -half_w,
            origin_y: -half_h,
            min_floor_x: isize::MAX,
            min_floor_y: isize::MAX,
            max_floor_x: isize::MIN,
            max_floor_y: isize::MIN,
            exit_world: None,
        }
    }

    /// Maps a world position to a cell of the inner grid.
    ///
    /// Returns `None` if the position is outside the current grid.
    #[must_use]
    pub fn world_to_grid(&self, wx: isize, wy: isize) -> Option<GridCoord2D> {
        let gx = wx.checked_sub(self.origin_x)?;
        let gy = wy.checked_sub(self.origin_y)?;
        if gx >= 0 && gx < signed(self.inner.width()) && gy >= 0 && gy < signed(self.inner.height())
        {
            Some(GridCoord2D::new(unsigned(gx), unsigned(gy)))
        } else {
            None
        }
    }

    /// Maps a cell of the inner grid to its world position.
    #[must_use]
    pub fn grid_to_world(&self, coord: GridCoord2D) -> (isize, isize) {
        (
            signed(coord.x) + self.origin_x,
            signed(coord.y) + self.origin_y,
        )
    }

    /// Grows the floor bounding box so that it contains the world position.
    ///
    /// [`Self::set_world`] calls this for new floor tiles. Call it directly
    /// only for floor written through [`Self::inner_mut`].
    pub fn update_floor_bounds(&mut self, wx: isize, wy: isize) {
        if wx < self.min_floor_x {
            self.min_floor_x = wx;
        }

        if wx > self.max_floor_x {
            self.max_floor_x = wx;
        }

        if wy < self.min_floor_y {
            self.min_floor_y = wy;
        }

        if wy > self.max_floor_y {
            self.max_floor_y = wy;
        }
    }

    /// Grows the grid so that the inclusive world rectangle fits inside it.
    ///
    /// Each side that is too small grows by a multiple of 16 tiles.
    /// Tiles and the exit keep their world positions. The call does nothing
    /// if the rectangle already fits.
    pub fn ensure_bounds(&mut self, min_x: isize, min_y: isize, max_x: isize, max_y: isize) {
        let current_width = signed(self.inner.width());
        let current_height = signed(self.inner.height());
        let expand_left = grow_low(self.origin_x, min_x);
        let expand_right = grow_high(self.origin_x + current_width, max_x);
        let expand_top = grow_low(self.origin_y, min_y);
        let expand_bottom = grow_high(self.origin_y + current_height, max_y);

        if expand_left == 0 && expand_right == 0 && expand_top == 0 && expand_bottom == 0 {
            return;
        }

        let new_width = unsigned(current_width + expand_left + expand_right);
        let new_height = unsigned(current_height + expand_top + expand_bottom);
        let mut new_grid = DungeonGrid::new(new_width, new_height);

        for old_y in 0..current_height {
            for old_x in 0..current_width {
                let old_coord = GridCoord2D::new(unsigned(old_x), unsigned(old_y));
                if let Some(tile) = self.inner.get(old_coord) {
                    let new_x = unsigned(old_x + expand_left);
                    let new_y = unsigned(old_y + expand_top);
                    new_grid.set(GridCoord2D::new(new_x, new_y), tile);
                }
            }
        }

        if let Some(exit_coord) = self.inner.exit() {
            let new_exit_x = unsigned(signed(exit_coord.x) + expand_left);
            let new_exit_y = unsigned(signed(exit_coord.y) + expand_top);
            new_grid.set_exit(GridCoord2D::new(new_exit_x, new_exit_y));
        }

        self.origin_x -= expand_left;
        self.origin_y -= expand_top;
        self.inner = new_grid;
    }

    /// Writes a tile at a world position.
    ///
    /// The call does nothing if the position is outside the grid; call
    /// [`Self::ensure_bounds`] first. A passable tile on a cell that was not
    /// floor grows the floor bounding box.
    pub fn set_world(&mut self, wx: isize, wy: isize, tile: TileType) {
        if let Some(coord) = self.world_to_grid(wx, wy) {
            let was_floor = self.inner.is_floor(coord);
            self.inner.set(coord, tile);

            if tile.is_passable() && !was_floor {
                self.update_floor_bounds(wx, wy);
            }
        }
    }

    /// Reads the tile at a world position, or `None` outside the grid.
    #[must_use]
    pub fn get_world(&self, wx: isize, wy: isize) -> Option<TileType> {
        self.world_to_grid(wx, wy)
            .and_then(|coord| self.inner.get(coord))
    }

    /// Returns `true` if the world position is inside the grid and is floor.
    #[must_use]
    pub fn is_floor_world(&self, wx: isize, wy: isize) -> bool {
        self.world_to_grid(wx, wy)
            .is_some_and(|coord| self.inner.is_floor(coord))
    }

    /// Sets the exit to a world position.
    ///
    /// The exit is kept in world coordinates, so it also survives a later
    /// [`Self::finalize`] when the position is outside the grid now.
    pub fn set_exit_world(&mut self, wx: isize, wy: isize) {
        self.exit_world = Some((wx, wy));
        if let Some(coord) = self.world_to_grid(wx, wy) {
            self.inner.set_exit(coord);
        }
    }

    /// Trims the grid to the floor bounding box and returns a plain [`DungeonGrid`].
    ///
    /// `padding` adds that many tiles on each side of the floor bounding box,
    /// as far as the current grid reaches. The output is at least 1x1. The
    /// exit is clamped into the output. Walls and edge masks are recomputed.
    #[must_use]
    pub fn finalize(self, padding: usize) -> DungeonGrid {
        let bounds = self.trimmed_bounds(signed(padding));
        let final_width = unsigned((bounds.max_x - bounds.min_x + 1).max(1));
        let final_height = unsigned((bounds.max_y - bounds.min_y + 1).max(1));
        let mut final_grid = DungeonGrid::new(final_width, final_height);

        self.copy_into(&mut final_grid, bounds);

        let exit_world = self
            .exit_world
            .or_else(|| self.inner.exit().map(|coord| self.grid_to_world(coord)));

        if let Some((exit_wx, exit_wy)) = exit_world {
            let exit_x = clamp_to_len(exit_wx - bounds.min_x, final_width);
            let exit_y = clamp_to_len(exit_wy - bounds.min_y, final_height);
            final_grid.set_exit(GridCoord2D::new(exit_x, exit_y));
        }

        final_grid.place_walls();
        final_grid.compute_edge_masks();

        final_grid
    }

    /// Computes the padded floor bounding box, clamped to the current grid.
    ///
    /// Without any floor, the box starts at world `(0, 0)` before clamping.
    fn trimmed_bounds(&self, padding: isize) -> WorldRect {
        let content_min_x = if self.min_floor_x == isize::MAX {
            0
        } else {
            self.min_floor_x - padding
        };
        let content_min_y = if self.min_floor_y == isize::MAX {
            0
        } else {
            self.min_floor_y - padding
        };
        let content_max_x = if self.max_floor_x == isize::MIN {
            0
        } else {
            self.max_floor_x + padding
        };
        let content_max_y = if self.max_floor_y == isize::MIN {
            0
        } else {
            self.max_floor_y + padding
        };

        WorldRect {
            min_x: content_min_x.max(self.origin_x),
            min_y: content_min_y.max(self.origin_y),
            max_x: content_max_x.min(self.origin_x + signed(self.inner.width()) - 1),
            max_y: content_max_y.min(self.origin_y + signed(self.inner.height()) - 1),
        }
    }

    /// Copies every tile inside `bounds` to `target`, with `bounds.min` at `target` cell `(0, 0)`.
    fn copy_into(&self, target: &mut DungeonGrid, bounds: WorldRect) {
        for old_y in 0..signed(self.inner.height()) {
            for old_x in 0..signed(self.inner.width()) {
                let world_x = old_x + self.origin_x;
                let world_y = old_y + self.origin_y;

                if !bounds.contains(world_x, world_y) {
                    continue;
                }

                let old_coord = GridCoord2D::new(unsigned(old_x), unsigned(old_y));
                let new_x = unsigned(world_x - bounds.min_x);
                let new_y = unsigned(world_y - bounds.min_y);

                if let Some(tile) = self.inner.get(old_coord) {
                    target.set(GridCoord2D::new(new_x, new_y), tile);
                }
            }
        }
    }

    /// Borrows the inner grid.
    #[must_use]
    pub fn inner(&self) -> &DungeonGrid {
        &self.inner
    }

    /// Borrows the inner grid mutably.
    ///
    /// Writes through this reference do not update the floor bounding box;
    /// call [`Self::update_floor_bounds`] for new floor tiles.
    pub fn inner_mut(&mut self) -> &mut DungeonGrid {
        &mut self.inner
    }
}

/// Returns how many tiles the low side (left or top) must grow.
///
/// `origin` is the current low edge and `wanted` the smallest world
/// coordinate that must fit. The result is `0` or a multiple of [`EXPAND_CHUNK`].
fn grow_low(origin: isize, wanted: isize) -> isize {
    if wanted < origin {
        ((origin - wanted + EXPAND_CHUNK - 1) / EXPAND_CHUNK) * EXPAND_CHUNK
    } else {
        0
    }
}

/// Returns how many tiles the high side (right or bottom) must grow.
///
/// `end` is the first world coordinate past the current high edge and
/// `wanted` the largest world coordinate that must fit. The result is `0` or a
/// multiple of [`EXPAND_CHUNK`].
fn grow_high(end: isize, wanted: isize) -> isize {
    if wanted >= end {
        ((wanted - end + EXPAND_CHUNK) / EXPAND_CHUNK) * EXPAND_CHUNK
    } else {
        0
    }
}

/// Clamps a signed offset into `0..len` and returns it as an index.
///
/// `len` must be at least 1.
fn clamp_to_len(offset: isize, len: usize) -> usize {
    unsigned(offset.max(0).min(signed(len) - 1))
}

/// Converts a grid size or index to a signed world offset.
///
/// # Panics
///
/// Panics if the value exceeds `isize::MAX`. A grid that large cannot be
/// allocated, so this does not occur.
fn signed(value: usize) -> isize {
    isize::try_from(value).expect("grid sizes fit in isize")
}

/// Converts a signed offset that is known to be non-negative to an index.
///
/// # Panics
///
/// Panics if the value is negative. Callers check the bounds first.
fn unsigned(value: isize) -> usize {
    usize::try_from(value).expect("offset is inside the grid")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_grid_origin_at_center() {
        let grid = DynDungeonGrid::new(32, 32);
        assert_eq!(grid.origin_x, -16);
        assert_eq!(grid.origin_y, -16);
        assert_eq!(grid.inner.width(), 32);
        assert_eq!(grid.inner.height(), 32);
    }

    #[test]
    fn test_world_to_grid_conversion() {
        let grid = DynDungeonGrid::new(32, 32);

        // World (0, 0) should map to grid (16, 16)
        let coord = grid.world_to_grid(0, 0).unwrap();
        assert_eq!(coord.x, 16);
        assert_eq!(coord.y, 16);

        // World (-16, -16) should map to grid (0, 0)
        let coord = grid.world_to_grid(-16, -16).unwrap();
        assert_eq!(coord.x, 0);
        assert_eq!(coord.y, 0);

        // World (15, 15) should map to grid (31, 31)
        let coord = grid.world_to_grid(15, 15).unwrap();
        assert_eq!(coord.x, 31);
        assert_eq!(coord.y, 31);
    }

    #[test]
    fn test_grid_to_world_conversion() {
        let grid = DynDungeonGrid::new(32, 32);

        let (wx, wy) = grid.grid_to_world(GridCoord2D::new(16, 16));
        assert_eq!(wx, 0);
        assert_eq!(wy, 0);

        let (wx, wy) = grid.grid_to_world(GridCoord2D::new(0, 0));
        assert_eq!(wx, -16);
        assert_eq!(wy, -16);
    }

    #[test]
    fn test_set_world_and_get_world() {
        let mut grid = DynDungeonGrid::new(32, 32);
        grid.set_world(0, 0, TileType::Floor);
        grid.update_floor_bounds(0, 0);

        assert_eq!(grid.get_world(0, 0), Some(TileType::Floor));
        assert!(grid.is_floor_world(0, 0));
        assert!(!grid.is_floor_world(1, 0));
    }

    #[test]
    fn test_expand_right() {
        let mut grid = DynDungeonGrid::new(32, 32);
        // Initial right boundary is at world x = 15
        assert_eq!(grid.origin_x + signed(grid.inner.width()), 16);

        // Request a tile beyond the right boundary
        grid.ensure_bounds(0, 0, 20, 0);
        assert!(grid.inner.width() >= 37); // 32 + at least 5 to reach 20
        assert_eq!(grid.get_world(20, 0), Some(TileType::Empty));
    }

    #[test]
    fn test_expand_left() {
        let mut grid = DynDungeonGrid::new(32, 32);
        // Initial left boundary is at world x = -16

        // Request a tile beyond the left boundary
        grid.ensure_bounds(-20, 0, 0, 0);
        assert!(grid.inner.width() >= 36); // 32 + at least 4 to reach -20
        assert_eq!(grid.get_world(-20, 0), Some(TileType::Empty));
    }

    #[test]
    fn test_expand_top() {
        let mut grid = DynDungeonGrid::new(32, 32);

        grid.ensure_bounds(0, -20, 0, 0);
        assert!(grid.inner.height() >= 36);
        assert_eq!(grid.get_world(0, -20), Some(TileType::Empty));
    }

    #[test]
    fn test_expand_bottom() {
        let mut grid = DynDungeonGrid::new(32, 32);

        grid.ensure_bounds(0, 0, 0, 20);
        assert!(grid.inner.height() >= 37);
        assert_eq!(grid.get_world(0, 20), Some(TileType::Empty));
    }

    #[test]
    fn test_expand_all_directions() {
        let mut grid = DynDungeonGrid::new(32, 32);

        grid.ensure_bounds(-20, -20, 20, 20);
        assert!(grid.inner.width() >= 41);
        assert!(grid.inner.height() >= 41);
        assert_eq!(grid.get_world(-20, -20), Some(TileType::Empty));
        assert_eq!(grid.get_world(20, 20), Some(TileType::Empty));
    }

    #[test]
    fn test_finalize_trims_correctly() {
        let mut grid = DynDungeonGrid::new(32, 32);

        // Place floor tiles in a small region
        for x in -5..=5 {
            for y in -3..=3 {
                grid.ensure_bounds(x, y, x, y);
                grid.set_world(x, y, TileType::Floor);
            }
        }

        let final_grid = grid.finalize(0);
        assert_eq!(final_grid.width(), 11);
        assert_eq!(final_grid.height(), 7);
    }

    #[test]
    fn test_finalize_preserves_exit() {
        let mut grid = DynDungeonGrid::new(32, 32);

        for x in -5..=5 {
            grid.ensure_bounds(x, 0, x, 0);
            grid.set_world(x, 0, TileType::Floor);
        }
        grid.set_exit_world(5, 0);

        let final_grid = grid.finalize(0);
        let exit = final_grid.exit().unwrap();

        // Exit should be at (10, 3) in the trimmed grid
        // The content goes from x=-5 to x=5, so width=11, and exit at world x=5 maps to grid x=10
        assert_eq!(exit.x, 10);
    }

    #[test]
    fn test_finalize_with_padding() {
        let mut grid = DynDungeonGrid::new(32, 32);

        for x in -3..=3 {
            for y in -2..=2 {
                grid.ensure_bounds(x, y, x, y);
                grid.set_world(x, y, TileType::Floor);
            }
        }

        let final_grid = grid.finalize(2);
        assert_eq!(final_grid.width(), 11); // 7 + 2*2 = 11
        assert_eq!(final_grid.height(), 9); // 5 + 2*2 = 9
    }

    #[test]
    fn test_finalize_recomputes_walls() {
        let mut grid = DynDungeonGrid::new(32, 32);

        // Place a single floor tile at origin
        grid.ensure_bounds(0, 0, 0, 0);
        grid.set_world(0, 0, TileType::Floor);

        // Finalize with padding to have room for walls
        let final_grid = grid.finalize(1);

        // Grid should be 3x3 (from -1 to 1 with padding)
        assert_eq!(final_grid.width(), 3);
        assert_eq!(final_grid.height(), 3);

        // Center should be floor
        let center = GridCoord2D::new(1, 1);
        assert_eq!(final_grid.get(center), Some(TileType::Floor));

        // All 4 neighbors should be walls
        assert_eq!(final_grid.get(GridCoord2D::new(0, 1)), Some(TileType::Wall));
        assert_eq!(final_grid.get(GridCoord2D::new(2, 1)), Some(TileType::Wall));
        assert_eq!(final_grid.get(GridCoord2D::new(1, 0)), Some(TileType::Wall));
        assert_eq!(final_grid.get(GridCoord2D::new(1, 2)), Some(TileType::Wall));
    }

    #[test]
    fn test_expand_preserves_existing_tiles() {
        let mut grid = DynDungeonGrid::new(32, 32);

        // Place floor at center
        grid.set_world(0, 0, TileType::Floor);
        grid.update_floor_bounds(0, 0);

        // Expand in all directions
        grid.ensure_bounds(-20, -20, 20, 20);

        // Original floor should still be there
        assert_eq!(grid.get_world(0, 0), Some(TileType::Floor));
        assert!(grid.is_floor_world(0, 0));
    }

    #[test]
    fn test_chunk_expansion_amortization() {
        let mut grid = DynDungeonGrid::new(32, 32);

        // Request just beyond current boundary
        let initial_width = grid.inner.width();
        grid.ensure_bounds(0, 0, 16, 0); // Right at boundary + 1

        // Should have expanded by EXPAND_CHUNK (16), not by 1
        assert_eq!(grid.inner.width(), initial_width + EXPAND_CHUNK as usize);
    }
}
