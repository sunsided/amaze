//! Neighbour masks and autotiling indices for tile renderers.
//!
//! A renderer picks a tile from which neighbours of a cell share its terrain. Masks list the
//! neighbours clockwise from north, one bit each:
//!
//! | bit | 4-mask | 8-mask    |
//! |-----|--------|-----------|
//! | 0   | north  | north     |
//! | 1   | east   | northeast |
//! | 2   | south  | east      |
//! | 3   | west   | southeast |
//! | 4   |        | south     |
//! | 5   |        | southwest |
//! | 6   |        | west      |
//! | 7   |        | northwest |
//!
//! A 4-mask indexes a 16-tile set directly. An 8-mask has 256 values, but a corner only
//! matters when both edges next to it match, so [`blob_mask`] reduces it to one of the 47
//! tiles of a blob tileset and [`blob_tile`] numbers those `0..47`
//! (Boris the Brave, *Tileset roundup*).

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use super::{DungeonGrid, TileType};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};

/// Neighbour offsets of an 8-mask in bit order, clockwise from north (y grows downwards).
const OFFSETS8: [(isize, isize); 8] = [
    (0, -1),
    (1, -1),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
];

/// Number of distinct blob tiles.
pub const BLOB_TILE_COUNT: usize = 47;

/// The reduced 8-masks of the blob tileset, ascending; [`blob_tile`] is an index into this.
pub const BLOB_MASKS: [u8; BLOB_TILE_COUNT] = blob_masks();

/// Clears every corner bit of `mask8` whose two neighbouring edge bits are not both set, so
/// all 8-masks that look the same map to one of the 47 blob tiles.
///
/// # Examples
///
/// ```
/// use amaze::dungeon::autotile::blob_mask;
///
/// // Northeast without north and east is not a visible corner.
/// assert_eq!(blob_mask(0b0000_0010), 0);
/// assert_eq!(blob_mask(0b0000_0111), 0b0000_0111);
/// ```
#[must_use]
pub const fn blob_mask(mask8: u8) -> u8 {
    let mut reduced = mask8 & 0b0101_0101;
    let mut corner = 1;
    while corner < 8 {
        let before = 1 << (corner - 1);
        let after = 1 << ((corner + 1) % 8);
        if mask8 & before != 0 && mask8 & after != 0 {
            reduced |= mask8 & (1 << corner);
        }
        corner += 2;
    }

    reduced
}

/// Returns the blob tile `0..47` of an 8-mask: the position of its [`blob_mask`] in
/// [`BLOB_MASKS`].
#[must_use]
pub const fn blob_tile(mask8: u8) -> usize {
    BLOB_TILE_OF_MASK[mask8 as usize] as usize
}

/// The blob tile of every 8-mask.
const BLOB_TILE_OF_MASK: [u8; 256] = blob_tile_table();

/// Collects the distinct reduced masks in ascending order.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the loop keeps `mask` below 256, so it fits u8; `TryFrom` is not const"
)]
const fn blob_masks() -> [u8; BLOB_TILE_COUNT] {
    let mut masks = [0; BLOB_TILE_COUNT];
    let mut count = 0;
    let mut mask: u16 = 0;
    while mask < 256 {
        let byte = mask as u8;
        if blob_mask(byte) == byte {
            masks[count] = byte;
            count += 1;
        }
        mask += 1;
    }

    assert!(count == BLOB_TILE_COUNT, "a blob tileset has 47 tiles");
    masks
}

/// Maps every 8-mask to the index of its reduced mask in [`BLOB_MASKS`].
#[expect(
    clippy::cast_possible_truncation,
    reason = "`mask` stays below 256 and `tile` below 47, so both fit u8; `TryFrom` is not const"
)]
const fn blob_tile_table() -> [u8; 256] {
    let mut table = [0; 256];
    let mut mask: u16 = 0;
    while mask < 256 {
        let reduced = blob_mask(mask as u8);
        let mut tile = 0;
        while BLOB_MASKS[tile] != reduced {
            tile += 1;
        }
        table[mask as usize] = tile as u8;
        mask += 1;
    }

    table
}

impl DungeonGrid {
    /// Returns the 8-mask of `coord`: bit `i` is set when the neighbour in direction `i`
    /// (clockwise from north) satisfies `matches`. Neighbours outside the grid are passed as
    /// `None`.
    ///
    /// # Examples
    ///
    /// ```
    /// use amaze::dungeon::{DungeonGrid, TileType};
    /// use amaze::preamble::GridCoord2D;
    ///
    /// let mut grid = DungeonGrid::new(3, 3);
    /// grid.set(GridCoord2D::new(1, 0), TileType::Floor);
    /// grid.set(GridCoord2D::new(2, 2), TileType::Floor);
    /// let mask = grid.neighbour_mask8(GridCoord2D::new(1, 1), |t| t == Some(TileType::Floor));
    /// assert_eq!(mask, 0b0000_1001);
    /// ```
    #[must_use]
    pub fn neighbour_mask8(
        &self,
        coord: GridCoord2D,
        matches: impl Fn(Option<TileType>) -> bool,
    ) -> u8 {
        OFFSETS8
            .iter()
            .enumerate()
            .filter(|&(_, &offset)| matches(self.neighbour_tile(coord, offset)))
            .fold(0, |mask, (bit, _)| mask | 1 << bit)
    }

    /// Returns the 4-mask of `coord` (north, east, south, west), an index into a 16-tile set.
    #[must_use]
    pub fn neighbour_mask4(
        &self,
        coord: GridCoord2D,
        matches: impl Fn(Option<TileType>) -> bool,
    ) -> u8 {
        let mask8 = self.neighbour_mask8(coord, matches);

        (0..4).fold(0, |mask, edge| mask | ((mask8 >> (2 * edge)) & 1) << edge)
    }

    /// Returns the blob tile `0..47` of the wall at `coord`, joined to neighbouring walls
    /// (cells outside the grid count as walls, so borders stay closed).
    #[must_use]
    pub fn wall_blob_tile(&self, coord: GridCoord2D) -> usize {
        blob_tile(self.neighbour_mask8(coord, |tile| tile.is_none_or(TileType::is_wall)))
    }

    /// Places walls on every empty cell next to a floor, diagonals included, so floors that
    /// only touch at a corner are sealed too. [`place_walls`](Self::place_walls) only looks
    /// at the four edge neighbours.
    pub fn place_walls8(&mut self) {
        let floors: Vec<GridCoord2D> = self.floor_iter().collect();
        for coord in floors {
            for offset in OFFSETS8 {
                if let Some(neighbour) = self.offset(coord, offset) {
                    if self.get(neighbour) == Some(TileType::Empty) {
                        self.set(neighbour, TileType::Wall);
                    }
                }
            }
        }
    }

    /// Returns the tile at `offset` from `coord`, or `None` outside the grid.
    fn neighbour_tile(&self, coord: GridCoord2D, offset: (isize, isize)) -> Option<TileType> {
        self.offset(coord, offset)
            .and_then(|neighbour| self.get(neighbour))
    }

    /// Returns `coord` moved by `offset`, or `None` outside the grid.
    fn offset(&self, coord: GridCoord2D, (dx, dy): (isize, isize)) -> Option<GridCoord2D> {
        let x = coord.x.checked_add_signed(dx)?;
        let y = coord.y.checked_add_signed(dy)?;

        (x < self.width() && y < self.height()).then(|| GridCoord2D::new(x, y))
    }
}
