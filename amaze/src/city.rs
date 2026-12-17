//! Top-down city maps: roads with classes, sidewalks, buildings on lots, parks, water and
//! plazas, plus road autotiling and road-graph extraction.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

mod blocks;
#[cfg(feature = "circuit")]
mod circuit;
mod cycles;
mod geometry;
mod graph;
mod growth;
mod land_use;
mod lots;
mod tensor;
mod town;

pub use blocks::BlockCity;
#[cfg(feature = "circuit")]
pub use circuit::CircuitBoard;
pub use cycles::LightCycles;
pub use graph::{RoadEdge, RoadGraph};
pub use growth::RoadGrowth;
pub use land_use::{LandUseGrowth, Zone, ZonedCity};
pub use lots::Lots;
pub use tensor::TensorStreets;
pub use town::MedievalTown;

use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use core::fmt::Write as _;

/// The class of a road tile, from widest and fastest to narrowest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum RoadClass {
    /// A multi-lane highway.
    Highway,
    /// A main street joining districts.
    Arterial,
    /// An ordinary street between blocks.
    Street,
    /// A narrow alley inside a block.
    Alley,
}

/// One tile of a [`CityGrid`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum CityTile {
    /// Nothing yet.
    #[default]
    Empty,
    /// A road of the given class.
    Road(RoadClass),
    /// A sidewalk along a road.
    Sidewalk,
    /// Part of a building.
    Building {
        /// Id of the lot the building stands on; tiles of one building share it.
        lot: u32,
        /// Height in storeys.
        height: u8,
    },
    /// A park or other green space.
    Park,
    /// Water: a river, lake or harbour.
    Water,
    /// An open paved square.
    Plaza,
    /// A city wall or other barrier.
    Wall,
}

impl CityTile {
    /// Returns whether people and vehicles can move across the tile: roads, sidewalks,
    /// parks and plazas.
    #[must_use]
    pub const fn is_walkable(self) -> bool {
        matches!(
            self,
            Self::Road(_) | Self::Sidewalk | Self::Park | Self::Plaza
        )
    }

    /// Returns the road class, or `None` for a tile that is no road.
    #[must_use]
    pub const fn road(self) -> Option<RoadClass> {
        match self {
            Self::Road(class) => Some(class),
            _ => None,
        }
    }
}

/// The shape of a road tile, from how many and which neighbours are roads too.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoadShape {
    /// No neighbouring road.
    Isolated,
    /// One neighbouring road.
    DeadEnd,
    /// Two opposite neighbouring roads.
    Straight,
    /// Two neighbouring roads at a right angle.
    Corner,
    /// Three neighbouring roads.
    Tee,
    /// Four neighbouring roads.
    Crossing,
}

impl RoadShape {
    /// Returns the shape for a [`CityGrid::road_mask`].
    #[must_use]
    pub const fn from_mask(mask: u8) -> Self {
        match (mask & 0b1111).count_ones() {
            0 => Self::Isolated,
            1 => Self::DeadEnd,
            2 if mask & 0b1111 == 0b0101 || mask & 0b1111 == 0b1010 => Self::Straight,
            2 => Self::Corner,
            3 => Self::Tee,
            _ => Self::Crossing,
        }
    }
}

/// The number of edge directions; slots 0 to 3 are north, east, south and west, matching
/// the bits of [`CityGrid::road_mask`].
pub(crate) const SLOTS: usize = 4;

/// A rectangular map of [`CityTile`]s; north is up, `y` grows southwards.
///
/// # Examples
///
/// ```
/// use amaze::city::{CityGrid, CityTile, RoadClass, RoadShape};
/// use amaze::preamble::GridCoord2D;
///
/// let mut city = CityGrid::new(5, 5);
/// for i in 0..5 {
///     city.set(GridCoord2D::new(i, 2), CityTile::Road(RoadClass::Street));
///     city.set(GridCoord2D::new(2, i), CityTile::Road(RoadClass::Arterial));
/// }
///
/// assert_eq!(city.road_shape(GridCoord2D::new(2, 2)), Some(RoadShape::Crossing));
/// assert_eq!(city.road_shape(GridCoord2D::new(0, 2)), Some(RoadShape::DeadEnd));
/// assert_eq!(city.road_graph().edges.len(), 4);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CityGrid {
    /// Width in tiles.
    width: usize,
    /// Height in tiles.
    height: usize,
    /// The tiles, row by row; `width × height` long.
    tiles: Vec<CityTile>,
}

impl CityGrid {
    /// Creates an empty city `width` × `height` tiles large.
    #[must_use]
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            tiles: vec![CityTile::Empty; width * height],
        }
    }

    /// Returns the tile at `coord`, or `None` outside the map.
    #[must_use]
    pub fn get(&self, coord: GridCoord2D) -> Option<CityTile> {
        self.index(coord).map(|index| self.tiles[index])
    }

    /// Sets the tile at `coord`; does nothing outside the map.
    pub fn set(&mut self, coord: GridCoord2D, tile: CityTile) {
        if let Some(index) = self.index(coord) {
            self.tiles[index] = tile;
        }
    }

    /// Returns every coordinate with its tile, row by row.
    pub fn iter(&self) -> impl Iterator<Item = (GridCoord2D, CityTile)> + '_ {
        self.tiles.iter().enumerate().map(|(index, &tile)| {
            (
                GridCoord2D::new(index % self.width, index / self.width),
                tile,
            )
        })
    }

    /// Returns the neighbour of `coord` in `slot` (0 north, 1 east, 2 south, 3 west), or
    /// `None` outside the map.
    pub(crate) fn neighbour(&self, coord: GridCoord2D, slot: usize) -> Option<GridCoord2D> {
        let (x, y) = match slot {
            0 => (Some(coord.x), coord.y.checked_sub(1)),
            1 => (Some(coord.x + 1), Some(coord.y)),
            2 => (Some(coord.x), Some(coord.y + 1)),
            _ => (coord.x.checked_sub(1), Some(coord.y)),
        };

        let neighbour = GridCoord2D::new(x?, y?);
        self.index(neighbour).map(|_| neighbour)
    }

    /// Returns the road autotile mask of `coord`: bit 0 (north), 1 (east), 2 (south) and
    /// 3 (west) are set where that neighbour is a road too, so a tileset with 16 road
    /// tiles can be indexed by it directly. `None` when `coord` is no road.
    #[must_use]
    pub fn road_mask(&self, coord: GridCoord2D) -> Option<u8> {
        self.get(coord)?.road()?;

        Some((0..SLOTS).fold(0, |mask, slot| {
            let road = self
                .neighbour(coord, slot)
                .and_then(|n| self.get(n)?.road())
                .is_some();
            mask | (u8::from(road) << slot)
        }))
    }

    /// Returns the shape of the road at `coord`, or `None` when it is no road.
    #[must_use]
    pub fn road_shape(&self, coord: GridCoord2D) -> Option<RoadShape> {
        self.road_mask(coord).map(RoadShape::from_mask)
    }

    /// Returns the road network as a graph: intersections and dead ends become nodes,
    /// and the road runs between them become edges.
    #[must_use]
    pub fn road_graph(&self) -> RoadGraph {
        RoadGraph::of(self)
    }

    /// Returns the map in the Moving AI benchmark format (`type octile`): `.` for walkable
    /// tiles, `W` for water and `@` for everything else.
    #[must_use]
    pub fn to_moving_ai(&self) -> String {
        let mut map = String::new();
        let _ = write!(
            map,
            "type octile\nheight {}\nwidth {}\nmap\n",
            self.height, self.width
        );
        for row in self.tiles.chunks(self.width.max(1)) {
            map.extend(row.iter().map(|tile| match tile {
                tile if tile.is_walkable() => '.',
                CityTile::Water => 'W',
                _ => '@',
            }));
            map.push('\n');
        }

        map
    }

    /// Returns the index of `coord` in `tiles`, or `None` outside the map.
    fn index(&self, coord: GridCoord2D) -> Option<usize> {
        (coord.x < self.width && coord.y < self.height).then(|| coord.y * self.width + coord.x)
    }
}

impl GetCoordinateBounds2D for CityGrid {
    fn width(&self) -> usize {
        self.width
    }

    fn height(&self) -> usize {
        self.height
    }
}
