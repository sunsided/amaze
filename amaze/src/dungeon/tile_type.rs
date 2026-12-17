//! The tile kinds of a [`DungeonGrid`](crate::dungeon::DungeonGrid).

/// Tile type for dungeon cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum TileType {
    /// Empty/uninitialized tile
    #[default]
    Empty,
    /// Floor tile (passable)
    Floor,
    /// Wall tile (impassable)
    Wall,
    /// Water, such as a lake: impassable, but open to the eye, unlike a wall.
    Water,
}

impl TileType {
    /// Returns true if this tile is passable (floor).
    #[inline]
    #[must_use]
    pub fn is_passable(self) -> bool {
        matches!(self, TileType::Floor)
    }

    /// Returns true if this tile is a wall.
    #[inline]
    #[must_use]
    pub fn is_wall(self) -> bool {
        matches!(self, TileType::Wall)
    }

    /// Returns true if this tile is water.
    #[inline]
    #[must_use]
    pub fn is_water(self) -> bool {
        matches!(self, TileType::Water)
    }

    /// Returns true if this tile is empty.
    #[inline]
    #[must_use]
    pub fn is_empty(self) -> bool {
        matches!(self, TileType::Empty)
    }
}
