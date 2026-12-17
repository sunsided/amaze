//! Block-wise model synthesis: large square maps solved in overlapping blocks.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use super::{Tileset, Wfc, WfcError};
use crate::topology::SquareTopology;

/// The square grid's slots: north, east, south, west, with offsets.
const SLOTS: [(isize, isize); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// A block that has just been solved, for streaming results.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SolvedBlock {
    /// Left column.
    pub x: usize,
    /// Top row.
    pub y: usize,
    /// Width in cells.
    pub width: usize,
    /// Height in cells.
    pub height: usize,
}

/// Block-wise model synthesis (Merrell) with Punch-Out Model Synthesis retries (Zzyzek
/// 2025, arXiv 2501.14786) over the simple tiled [`Wfc`], for maps too large to solve in
/// one go: the map is covered by blocks that overlap by half. Each block is solved anew,
/// with the cells around it that are already solved pinning its edge, so the map stays
/// consistent after every block. When a block fails, a block grown on every side (a punch
/// through part of the solved map) is tried with a new seed.
///
/// The tileset is read as square: four sockets per tile, north, east, south and west.
///
/// # Examples
///
/// ```
/// use amaze::wfc::{BlockSynthesis, Tile, Tileset};
///
/// let tiles = (0..16_u32).map(|m| Tile::new(1.0, (0..4).map(|b| (m >> b) & 1).collect())).collect();
/// let tileset = Tileset::new(tiles)?;
/// let map = BlockSynthesis::new(&tileset, 3).solve(64, 40)?;
/// assert_eq!(map.len(), 64 * 40);
/// # Ok::<(), Box<dyn core::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy)]
pub struct BlockSynthesis<'a> {
    /// The tiles, with four sockets each.
    tileset: &'a Tileset,
    /// Seed of the random number generator.
    seed: u64,
    /// Block side in cells.
    block: usize,
    /// Grown retries per block before giving up.
    attempts: usize,
}

impl<'a> BlockSynthesis<'a> {
    /// Creates a synthesis with 16-cell blocks and 4 retries per block.
    #[must_use]
    pub const fn new(tileset: &'a Tileset, seed: u64) -> Self {
        Self {
            tileset,
            seed,
            block: 16,
            attempts: 4,
        }
    }

    /// Sets the block side in cells, at least 2.
    #[must_use]
    pub const fn with_block(mut self, block: usize) -> Self {
        self.block = if block < 2 { 2 } else { block };
        self
    }

    /// Sets the grown retries per block before giving up.
    #[must_use]
    pub const fn with_attempts(mut self, attempts: usize) -> Self {
        self.attempts = attempts;
        self
    }

    /// Returns the tile of every cell of a `width` × `height` map, row by row.
    ///
    /// # Errors
    ///
    /// [`WfcError::BudgetExhausted`] when a block fails on every retry.
    pub fn solve(&self, width: usize, height: usize) -> Result<Vec<usize>, WfcError> {
        self.solve_with(width, height, |_, _| {})
    }

    /// Solves like [`Self::solve`] and hands each solved block and the map so far to
    /// `visit`, so callers can stream it.
    ///
    /// # Errors
    ///
    /// As [`Self::solve`].
    pub fn solve_with(
        &self,
        width: usize,
        height: usize,
        mut visit: impl FnMut(SolvedBlock, &[Option<usize>]),
    ) -> Result<Vec<usize>, WfcError> {
        let mut map: Vec<Option<usize>> = vec![None; width * height];
        let step = (self.block / 2).max(1);
        for (index, (x, y)) in starts(width, self.block, step)
            .flat_map(|x| starts(height, self.block, step).map(move |y| (x, y)))
            .enumerate()
        {
            let solved = (0..=self.attempts).find_map(|attempt| {
                let grow = attempt * step;
                let area = SolvedBlock {
                    x: x.saturating_sub(grow),
                    y: y.saturating_sub(grow),
                    width: (x + self.block + grow).min(width) - x.saturating_sub(grow),
                    height: (y + self.block + grow).min(height) - y.saturating_sub(grow),
                };
                let seed = self
                    .seed
                    .wrapping_add((index * (self.attempts + 1) + attempt) as u64);
                self.solve_block(&mut map, width, area, seed)
                    .then_some(area)
            });

            let area = solved.ok_or(WfcError::BudgetExhausted)?;
            visit(area, &map);
        }

        Ok(map.into_iter().map(|tile| tile.unwrap_or(0)).collect())
    }

    /// Solves `area` anew, pinned by the solved cells around it, and writes it into `map`;
    /// returns whether it worked.
    fn solve_block(
        &self,
        map: &mut [Option<usize>],
        width: usize,
        area: SolvedBlock,
        seed: u64,
    ) -> bool {
        let local = SquareTopology::new(area.width, area.height);
        let allowed: Vec<u64> = (0..area.width * area.height)
            .map(|cell| {
                let (x, y) = (area.x + cell % area.width, area.y + cell / area.width);
                self.pinned(map, width, area, x, y)
            })
            .collect();

        let Ok(tiles) = Wfc::new(&local, self.tileset, seed).solve_within(&allowed) else {
            return false;
        };

        for (cell, tile) in tiles.into_iter().enumerate() {
            map[(area.y + cell / area.width) * width + area.x + cell % area.width] = Some(tile);
        }

        true
    }

    /// Returns the tiles the cell `(x, y)` of `area` may hold next to the solved cells
    /// outside `area`.
    fn pinned(
        &self,
        map: &[Option<usize>],
        width: usize,
        area: SolvedBlock,
        x: usize,
        y: usize,
    ) -> u64 {
        let height = map.len() / width;
        let inside = |nx: usize, ny: usize| {
            (area.x..area.x + area.width).contains(&nx)
                && (area.y..area.y + area.height).contains(&ny)
        };

        SLOTS
            .iter()
            .enumerate()
            .fold(u64::MAX, |allowed, (slot, &(dx, dy))| {
                let neighbour = x
                    .checked_add_signed(dx)
                    .zip(y.checked_add_signed(dy))
                    .filter(|&(nx, ny)| nx < width && ny < height && !inside(nx, ny));
                match neighbour.and_then(|(nx, ny)| map[ny * width + nx]) {
                    // The outside cell holds `tile`; this cell sits across its opposite slot.
                    Some(tile) => allowed & self.tileset.supported(1 << tile, (slot + 2) % 4, slot),
                    None => allowed,
                }
            })
    }
}

/// Returns block starts along a side of `size` cells, `step` apart, the last flush with
/// the end.
fn starts(size: usize, block: usize, step: usize) -> impl Iterator<Item = usize> + Clone {
    let last = size.saturating_sub(block);
    (0..=last)
        .step_by(step)
        .chain((!last.is_multiple_of(step)).then_some(last))
}
