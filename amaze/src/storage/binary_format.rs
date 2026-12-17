//! The compact binary maze format: a 10-byte header, then one wall byte per cell.
//!
//! The header holds the magic bytes `AMZE`, the format version, the maze type code and the
//! width and height as little-endian `u16` values.

use super::cells::{WallCells, decode_cells};
use crate::wall4_grid::Wall4Grid;
use crate::wall6_grid::Wall6Grid;
use std::io;

/// The four bytes at the start of every binary maze.
const MAGIC: [u8; 4] = *b"AMZE";
/// The format version that this module writes and reads. Other versions are refused.
const VERSION: u8 = 1;
/// The magic bytes, the version, the maze type and the two `u16` sides.
const HEADER_LEN: usize = 10;

/// Why a maze cannot be written to or read from the binary format.
#[derive(Debug)]
pub enum BinaryError {
    /// An I/O operation failed.
    Io(io::Error),
    /// The header is too short, has wrong magic bytes, an unknown version or a different
    /// maze type. The text tells which check failed.
    InvalidHeader(String),
    /// The header is valid but the size or the cell bytes are not. The text tells why.
    InvalidData(String),
}

impl core::fmt::Display for BinaryError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            BinaryError::Io(e) => write!(f, "I/O error: {e}"),
            BinaryError::InvalidHeader(msg) => write!(f, "Invalid header: {msg}"),
            BinaryError::InvalidData(msg) => write!(f, "Invalid data: {msg}"),
        }
    }
}

impl core::error::Error for BinaryError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            BinaryError::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for BinaryError {
    fn from(e: io::Error) -> Self {
        BinaryError::Io(e)
    }
}

/// Encodes a maze into the binary format.
pub trait ToBinary {
    /// Returns the header and the wall bytes of the maze.
    ///
    /// # Errors
    ///
    /// Returns [`BinaryError::InvalidData`] when the width or the height is larger than
    /// [`u16::MAX`].
    fn to_binary(&self) -> Result<Vec<u8>, BinaryError>;
}

/// Decodes a maze from the binary format.
pub trait FromBinary: Sized {
    /// Reads a maze from `data`, which must hold exactly the header and one byte per cell.
    ///
    /// # Errors
    ///
    /// Returns [`BinaryError::InvalidHeader`] when `data` is shorter than the header, the
    /// magic bytes or the version do not match, or the data stores a different maze type.
    /// Returns [`BinaryError::InvalidData`] when the cell count does not match the size or
    /// a wall byte sets bits outside the grid's directions.
    fn from_binary(data: &[u8]) -> Result<Self, BinaryError>;
}

impl ToBinary for Wall4Grid {
    fn to_binary(&self) -> Result<Vec<u8>, BinaryError> {
        encode(self)
    }
}

impl FromBinary for Wall4Grid {
    fn from_binary(data: &[u8]) -> Result<Self, BinaryError> {
        decode(data)
    }
}

impl ToBinary for Wall6Grid {
    fn to_binary(&self) -> Result<Vec<u8>, BinaryError> {
        encode(self)
    }
}

impl FromBinary for Wall6Grid {
    fn from_binary(data: &[u8]) -> Result<Self, BinaryError> {
        decode(data)
    }
}

/// Writes the header and the wall bytes of `grid`; each side must fit in a `u16`.
fn encode<T: WallCells>(grid: &T) -> Result<Vec<u8>, BinaryError> {
    let side = |cells: usize| {
        u16::try_from(cells).map_err(|_| {
            BinaryError::InvalidData(format!("a side of {cells} cells does not fit in 16 bits"))
        })
    };
    let (width, height) = grid.size();
    let (width, height) = (side(width)?, side(height)?);

    let cells = grid.cells();
    let mut buf = Vec::with_capacity(HEADER_LEN + cells.len());
    buf.extend_from_slice(&MAGIC);
    buf.extend_from_slice(&[VERSION, T::CODE]);
    buf.extend_from_slice(&width.to_le_bytes());
    buf.extend_from_slice(&height.to_le_bytes());
    buf.extend_from_slice(&cells);
    Ok(buf)
}

/// Reads a grid of type `T`, refusing a wrong header or anything but one byte per cell.
fn decode<T: WallCells>(data: &[u8]) -> Result<T, BinaryError> {
    let Some((header, cells)) = data.split_first_chunk::<HEADER_LEN>() else {
        return Err(BinaryError::InvalidHeader("data too short".into()));
    };
    if header[0..4] != MAGIC {
        return Err(BinaryError::InvalidHeader("invalid magic bytes".into()));
    }
    if header[4] != VERSION {
        return Err(BinaryError::InvalidHeader(format!(
            "unsupported version {}",
            header[4]
        )));
    }
    if header[5] != T::CODE {
        return Err(BinaryError::InvalidHeader(format!(
            "not a {} maze",
            T::NAME
        )));
    }

    let width = u16::from_le_bytes([header[6], header[7]]);
    let height = u16::from_le_bytes([header[8], header[9]]);
    decode_cells(width.into(), height.into(), cells)
        .map_err(|e| BinaryError::InvalidData(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generators::RecursiveBacktracker4;

    #[test]
    fn roundtrip_square_maze() {
        let maze = RecursiveBacktracker4::new_from_seed(42).generate(10, 10);
        let bytes = maze.to_binary().unwrap();
        let restored = Wall4Grid::from_binary(&bytes).unwrap();

        assert_eq!(maze.width(), restored.width());
        assert_eq!(maze.height(), restored.height());
        for coord in maze.coords() {
            assert_eq!(maze[coord], restored[coord]);
        }
    }

    #[test]
    fn invalid_magic_returns_error() {
        let data = [0, 0, 0, 0, 1, 0, 0, 0, 0, 0];
        assert!(Wall4Grid::from_binary(&data).is_err());
    }

    #[test]
    fn too_short_returns_error() {
        assert!(Wall4Grid::from_binary(b"AMZE").is_err());
    }

    #[test]
    fn header_without_height_returns_error() {
        assert!(Wall4Grid::from_binary(b"AMZE\x01\x00\x05\x00").is_err());
        assert!(Wall6Grid::from_binary(b"AMZE\x01\x01\x05\x00\x01").is_err());
    }

    #[test]
    fn trailing_bytes_return_error() {
        let mut bytes = Wall4Grid::new(2, 2).to_binary().unwrap();
        bytes.push(0);
        assert!(Wall4Grid::from_binary(&bytes).is_err());
    }

    #[test]
    fn side_beyond_u16_is_refused_on_save() {
        let grid = Wall4Grid::new(usize::from(u16::MAX) + 2, 1);
        assert!(matches!(grid.to_binary(), Err(BinaryError::InvalidData(_))));
    }

    #[test]
    #[cfg(feature = "generator-hex-recursive-backtracker")]
    fn hex_roundtrip() {
        use crate::generators::RecursiveBacktracker6;
        let maze = RecursiveBacktracker6::new_from_seed(42).generate(5, 5);
        let bytes = maze.to_binary().unwrap();
        let restored = Wall6Grid::from_binary(&bytes).unwrap();

        assert_eq!(maze.width(), restored.width());
        assert_eq!(maze.height(), restored.height());
        for coord in maze.coords() {
            assert_eq!(*maze.get(coord).unwrap(), *restored.get(coord).unwrap());
        }
    }
}
