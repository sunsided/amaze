//! Square mazes on caller-provided storage, for targets without an allocator.
//!
//! Everything here builds on `core` alone: no heap, no floats and no `rand`. Cells are
//! `u8` indices, row by row, so a maze has at most 255 cells; the index `255` is never a
//! cell, and [`UNREACHED`] marks cells a distance search did not reach. The code is clean
//! for 16-bit `usize` targets such as AVR.
//!
//! A [`FixedMaze`] keeps its passages bit-packed in a byte slice the caller owns: two bits
//! per cell, one for the passage east and one for the passage south, so an 80-cell maze
//! takes 20 bytes ([`FixedMaze::bytes_needed`]). The generators carve a perfect maze into
//! it, [`add_shortcuts`] adds loops, and [`distances`], [`diameter`] and [`bridges`]
//! analyse the result.
//!
//! Randomness comes from a [`FixedRng`], which any `FnMut() -> u16` already is.
//!
//! # Examples
//!
//! ```
//! use amaze::fixed::{FixedMaze, diameter, recursive_backtracker};
//!
//! let mut state = 0x2545_u16;
//! let mut rng = move || {
//!     state ^= state << 7;
//!     state ^= state >> 9;
//!     state ^= state << 8;
//!     state
//! };
//!
//! let mut bits = [0; FixedMaze::bytes_needed(8, 6)];
//! let mut scratch = [0; FixedMaze::bytes_needed(8, 6)];
//! let mut maze = FixedMaze::new(8, 6, &mut bits).expect("8 × 6 fits");
//! recursive_backtracker(&mut maze, &mut rng, &mut scratch);
//!
//! let mut dist = [0; 48];
//! let (start, exit) = diameter(&maze, &mut dist);
//! assert_eq!(dist[usize::from(start)], 0);
//! assert!(dist[usize::from(exit)] > 0);
//! ```

mod analysis;
mod generators;
#[cfg(test)]
mod tests;

pub use analysis::{add_shortcuts, bridges, diameter, distances};
pub use generators::{
    aldous_broder, binary_tree, hunt_and_kill, recursive_backtracker, sidewinder, wilson,
};

/// The distance [`distances`] gives a cell it did not reach.
pub const UNREACHED: u8 = u8::MAX;

/// A source of random numbers for the [`fixed`](self) generators.
///
/// Every closure `FnMut() -> u16` is one, so a target's own generator plugs in directly.
pub trait FixedRng {
    /// Returns the next random value; all 16 bits should be random.
    fn next_u16(&mut self) -> u16;
}

impl<F: FnMut() -> u16> FixedRng for F {
    fn next_u16(&mut self) -> u16 {
        self()
    }
}

/// Returns a random value in `0..n` by multiply-and-shift, which needs no division.
///
/// `n` must not be zero; for zero the result is zero.
fn below(rng: &mut impl FixedRng, n: u8) -> u8 {
    let scaled = (u32::from(rng.next_u16()) * u32::from(n)) >> 16;
    u8::try_from(scaled).unwrap_or(0)
}

/// A square-grid maze whose passages live in a byte slice the caller owns.
///
/// Cell `y * width + x` is at column `x` and row `y`. Each cell owns two bits: bit `2c`
/// says whether the passage east of cell `c` is open, bit `2c + 1` the passage south. The
/// passages west and north belong to the neighbouring cells, and passages that would
/// leave the grid are always closed.
#[derive(Debug)]
pub struct FixedMaze<'a> {
    /// The number of columns, at least 1.
    width: u8,
    /// The number of rows, at least 1; `width × height` is at most 255.
    height: u8,
    /// The passage bits, at least [`FixedMaze::bytes_needed`] bytes long.
    bits: &'a mut [u8],
}

impl<'a> FixedMaze<'a> {
    /// Returns how many bytes of storage a `width × height` maze needs: two bits per cell.
    ///
    /// The same size holds the scratch two-bit directions of
    /// [`recursive_backtracker`] and [`wilson`].
    #[must_use]
    pub const fn bytes_needed(width: u8, height: u8) -> usize {
        (width as usize * height as usize).div_ceil(4)
    }

    /// Creates a maze with every passage closed in `bits`.
    ///
    /// Returns `None` when `width` or `height` is zero, when the maze would have more than
    /// 255 cells, or when `bits` is shorter than [`FixedMaze::bytes_needed`].
    #[must_use]
    pub fn new(width: u8, height: u8, bits: &'a mut [u8]) -> Option<Self> {
        let cells = u16::from(width) * u16::from(height);
        let fits = width > 0 && height > 0 && u8::try_from(cells).is_ok();
        if !fits || bits.len() < Self::bytes_needed(width, height) {
            return None;
        }

        let mut maze = Self {
            width,
            height,
            bits,
        };
        maze.clear();

        Some(maze)
    }

    /// Returns the number of columns.
    #[must_use]
    pub const fn width(&self) -> u8 {
        self.width
    }

    /// Returns the number of rows.
    #[must_use]
    pub const fn height(&self) -> u8 {
        self.height
    }

    /// Returns the number of cells, `width × height`.
    #[must_use]
    pub const fn cell_count(&self) -> u8 {
        // `new` keeps the product within `u8`.
        self.width.wrapping_mul(self.height)
    }

    /// Closes every passage.
    pub fn clear(&mut self) {
        let len = Self::bytes_needed(self.width, self.height);
        self.bits[..len].fill(0);
    }

    /// Returns the cell next to `cell` in direction `direction`, or `None` past the edge
    /// of the grid or for a `cell` outside it.
    ///
    /// Directions are `0` north, `1` east, `2` south and `3` west; other values give
    /// `None`.
    #[must_use]
    pub fn adjacent(&self, cell: u8, direction: u8) -> Option<u8> {
        if cell >= self.cell_count() {
            return None;
        }

        let (x, y) = (cell % self.width, cell / self.width);
        match direction {
            0 if y > 0 => Some(cell - self.width),
            1 if x + 1 < self.width => Some(cell + 1),
            2 if y + 1 < self.height => Some(cell + self.width),
            3 if x > 0 => Some(cell - 1),
            _ => None,
        }
    }

    /// Returns the cells next to `cell` on the grid, open passage or not.
    pub fn adjacent_cells(&self, cell: u8) -> impl Iterator<Item = u8> + '_ {
        (0..4).filter_map(move |direction| self.adjacent(cell, direction))
    }

    /// Returns the cells `cell` has an open passage to.
    pub fn neighbours(&self, cell: u8) -> impl Iterator<Item = u8> + '_ {
        self.adjacent_cells(cell)
            .filter(move |&other| self.is_open(cell, other))
    }

    /// Returns how many open passages `cell` has; a dead end has one.
    #[must_use]
    pub fn degree(&self, cell: u8) -> u8 {
        // At most four, so the count fits.
        self.neighbours(cell).fold(0, |count, _| count + 1)
    }

    /// Returns whether the passage between `a` and `b` is open; `false` for cells that
    /// are not adjacent.
    #[must_use]
    pub fn is_open(&self, a: u8, b: u8) -> bool {
        self.bit(a, b)
            .is_some_and(|(byte, mask)| self.bits[byte] & mask != 0)
    }

    /// Opens the passage between `a` and `b`, and returns whether they are adjacent;
    /// for cells that are not, nothing changes.
    pub fn open(&mut self, a: u8, b: u8) -> bool {
        self.bit(a, b)
            .map(|(byte, mask)| self.bits[byte] |= mask)
            .is_some()
    }

    /// Closes the passage between `a` and `b`, and returns whether they are adjacent;
    /// for cells that are not, nothing changes.
    pub fn close(&mut self, a: u8, b: u8) -> bool {
        self.bit(a, b)
            .map(|(byte, mask)| self.bits[byte] &= !mask)
            .is_some()
    }

    /// Returns the direction from `from` to the adjacent cell `to`, in the numbering of
    /// [`FixedMaze::adjacent`].
    fn direction(&self, from: u8, to: u8) -> Option<u8> {
        (0..4).find(|&direction| self.adjacent(from, direction) == Some(to))
    }

    /// Returns the byte index and bit mask of the passage between `a` and `b`, or `None`
    /// when they are not adjacent.
    fn bit(&self, a: u8, b: u8) -> Option<(usize, u8)> {
        let (owner, south) = match self.direction(a, b)? {
            0 => (b, true),
            1 => (a, false),
            2 => (a, true),
            _ => (b, false),
        };
        let index = usize::from(owner) * 2 + usize::from(south);

        Some((index / 8, 1 << (index % 8)))
    }
}

/// Returns the two-bit value of `cell` in `buffer`, packed four to a byte.
fn get_pair(buffer: &[u8], cell: u8) -> u8 {
    let shift = (cell % 4) * 2;
    (buffer[usize::from(cell / 4)] >> shift) & 0b11
}

/// Stores the two-bit `value` of `cell` in `buffer`, packed four to a byte.
fn set_pair(buffer: &mut [u8], cell: u8, value: u8) {
    let shift = (cell % 4) * 2;
    let byte = &mut buffer[usize::from(cell / 4)];
    *byte = (*byte & !(0b11 << shift)) | ((value & 0b11) << shift);
}
