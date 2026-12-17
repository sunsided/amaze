//! Tiles with per-slot sockets, and the masks that make propagation cheap.

use crate::collections::HashMap;
use crate::prelude_alloc::*;
use rand::RngExt;
use rand::rngs::StdRng;

/// A tile: a weight for drawing it and one socket per slot. Neighbours fit when the
/// sockets they touch are equal.
#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    /// Relative frequency; positive.
    pub weight: f64,
    /// Socket of each slot, in the topology's slot order.
    pub sockets: Vec<u32>,
}

impl Tile {
    /// Creates a tile.
    #[must_use]
    pub const fn new(weight: f64, sockets: Vec<u32>) -> Self {
        Self { weight, sockets }
    }
}

/// Why a [`Tileset`] cannot be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TilesetError {
    /// There are no tiles.
    Empty,
    /// There are more than 64 tiles; domains are 64-bit sets.
    TooManyTiles,
    /// A tile's weight is not positive and finite.
    BadWeight(usize),
}

impl core::fmt::Display for TilesetError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Empty => write!(f, "the tileset has no tiles"),
            Self::TooManyTiles => write!(f, "the tileset has more than 64 tiles"),
            Self::BadWeight(tile) => write!(
                f,
                "tile {tile} has a weight that is not positive and finite"
            ),
        }
    }
}

impl core::error::Error for TilesetError {}

/// Up to 64 tiles with masks of the tiles per slot and socket.
#[derive(Debug, Clone, PartialEq)]
pub struct Tileset {
    /// The tiles.
    tiles: Vec<Tile>,
    /// For each slot, the tiles with each socket there.
    by_socket: Vec<HashMap<u32, u64>>,
}

impl Tileset {
    /// Creates a tileset.
    ///
    /// # Errors
    ///
    /// [`TilesetError::Empty`] without tiles, [`TilesetError::TooManyTiles`] with more
    /// than 64, [`TilesetError::BadWeight`] for a weight that is not positive and finite.
    pub fn new(tiles: Vec<Tile>) -> Result<Self, TilesetError> {
        if tiles.is_empty() {
            return Err(TilesetError::Empty);
        }

        if tiles.len() > 64 {
            return Err(TilesetError::TooManyTiles);
        }

        if let Some(bad) = tiles
            .iter()
            .position(|t| !(t.weight.is_finite() && t.weight > 0.0))
        {
            return Err(TilesetError::BadWeight(bad));
        }

        let slots = tiles.iter().map(|t| t.sockets.len()).max().unwrap_or(0);
        let mut by_socket = vec![HashMap::new(); slots];
        for (index, tile) in tiles.iter().enumerate() {
            for (slot, &socket) in tile.sockets.iter().enumerate() {
                *by_socket[slot].entry(socket).or_insert(0) |= 1 << index;
            }
        }

        Ok(Self { tiles, by_socket })
    }

    /// Returns the tiles.
    #[must_use]
    pub fn tiles(&self) -> &[Tile] {
        &self.tiles
    }

    /// Returns the tiles with exactly `slots` sockets.
    pub(super) fn fitting(&self, slots: usize) -> u64 {
        self.members(u64::MAX)
            .filter(|&t| self.tiles[t].sockets.len() == slots)
            .fold(0, |mask, t| mask | 1 << t)
    }

    /// Returns the tiles a neighbour may hold across `slot` of a cell holding one of
    /// `domain`, where the neighbour touches back through its slot `back`.
    pub(crate) fn supported(&self, domain: u64, slot: usize, back: usize) -> u64 {
        let Some(back_sockets) = self.by_socket.get(back) else {
            return 0;
        };

        self.members(domain)
            .filter_map(|t| self.tiles[t].sockets.get(slot))
            .fold(0, |mask, socket| {
                mask | back_sockets.get(socket).copied().unwrap_or(0)
            })
    }

    /// Returns the weighted Shannon entropy of `domain`.
    pub(super) fn entropy(&self, domain: u64) -> f64 {
        let weights: Vec<f64> = self.members(domain).map(|t| self.tiles[t].weight).collect();
        let total: f64 = weights.iter().sum();

        total.ln() - weights.iter().map(|w| w * w.ln()).sum::<f64>() / total
    }

    /// Draws a tile of the non-empty `domain` by weight.
    pub(super) fn pick(&self, domain: u64, rng: &mut StdRng) -> usize {
        let total: f64 = self.members(domain).map(|t| self.tiles[t].weight).sum();
        let mut roll = rng.random_range(0.0..total);
        let mut last = 0;
        for tile in self.members(domain) {
            last = tile;
            roll -= self.tiles[tile].weight;
            if roll < 0.0 {
                return tile;
            }
        }

        last
    }

    /// Returns the tiles in `domain`, lowest first.
    fn members(&self, domain: u64) -> impl Iterator<Item = usize> + '_ {
        (0..self.tiles.len()).filter(move |&t| domain & (1 << t) != 0)
    }
}
