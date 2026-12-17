//! The cell bytes shared by the binary and JSON formats: one wall byte per cell, row by row.

use crate::direction4::Direction4;
use crate::direction6::Direction6;
use crate::wall4_grid::Wall4Grid;
use crate::wall6_grid::Wall6Grid;
use core::fmt;

/// A wall grid stored as one wall byte per cell, row by row.
pub(crate) trait WallCells: Sized {
    /// The maze type name in JSON files.
    const NAME: &'static str;
    /// The maze type byte in binary files.
    #[cfg(feature = "binary-format")]
    const CODE: u8;
    /// The bits a wall byte may set.
    const MASK: u8;

    /// Returns the width and height in cells.
    fn size(&self) -> (usize, usize);

    /// Returns the wall bytes, row by row.
    fn cells(&self) -> Vec<u8>;

    /// Builds the grid from wall bytes that [`decode_cells`] has already checked.
    fn from_checked_cells(width: usize, height: usize, cells: &[u8]) -> Self;
}

/// Why stored cell bytes do not describe a grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CellError {
    /// `width × height` does not fit in `usize`.
    Size,
    /// There are not `width × height` cell bytes.
    Count {
        /// The number of cells that the size gives.
        expected: usize,
        /// The number of cell bytes that the data holds.
        got: usize,
    },
    /// A wall byte sets bits outside the grid's directions.
    Byte(u8),
}

impl fmt::Display for CellError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Size => write!(f, "the grid size overflows"),
            Self::Count { expected, got } => {
                write!(f, "expected {expected} cell bytes, got {got}")
            }
            Self::Byte(byte) => write!(f, "invalid wall byte 0b{byte:08b}"),
        }
    }
}

/// Checks `cells` against the size and the wall bits of `T`, then builds the grid.
pub(crate) fn decode_cells<T: WallCells>(
    width: usize,
    height: usize,
    cells: &[u8],
) -> Result<T, CellError> {
    let expected = width.checked_mul(height).ok_or(CellError::Size)?;
    if cells.len() != expected {
        return Err(CellError::Count {
            expected,
            got: cells.len(),
        });
    }

    if let Some(&byte) = cells.iter().find(|&&byte| byte & !T::MASK != 0) {
        return Err(CellError::Byte(byte));
    }

    Ok(T::from_checked_cells(width, height, cells))
}

impl WallCells for Wall4Grid {
    const NAME: &'static str = "square";
    #[cfg(feature = "binary-format")]
    const CODE: u8 = 0;
    const MASK: u8 = 0b0000_1111;

    fn size(&self) -> (usize, usize) {
        (self.width(), self.height())
    }

    fn cells(&self) -> Vec<u8> {
        self.coords().map(|cell| *self[cell]).collect()
    }

    fn from_checked_cells(width: usize, height: usize, cells: &[u8]) -> Self {
        let walls = cells
            .iter()
            .map(|&byte| Direction4::from_bits(byte))
            .collect();
        Self::from_walls(width, height, walls).expect("decode_cells checked the cell count")
    }
}

impl WallCells for Wall6Grid {
    const NAME: &'static str = "hex";
    #[cfg(feature = "binary-format")]
    const CODE: u8 = 1;
    const MASK: u8 = 0b0011_1111;

    fn size(&self) -> (usize, usize) {
        (self.width(), self.height())
    }

    fn cells(&self) -> Vec<u8> {
        self.coords().map(|cell| *self[cell]).collect()
    }

    fn from_checked_cells(width: usize, height: usize, cells: &[u8]) -> Self {
        let walls = cells
            .iter()
            .map(|&byte| Direction6::from_bits(byte))
            .collect();
        Self::from_walls(width, height, walls).expect("decode_cells checked the cell count")
    }
}
