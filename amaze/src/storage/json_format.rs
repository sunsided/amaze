use super::cells::{CellError, WallCells, decode_cells};
use crate::wall4_grid::Wall4Grid;
use crate::wall6_grid::Wall6Grid;

#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct MazeJson {
    version: u8,
    #[serde(rename = "type")]
    maze_type: String,
    width: usize,
    height: usize,
    cells: Vec<u8>,
}

#[derive(Debug)]
pub enum JsonError {
    Serialize(serde_json::Error),
    Deserialize(serde_json::Error),
    InvalidType(String),
    InvalidVersion(u8),
    InvalidCellCount {
        expected: usize,
        got: usize,
    },
    /// `width × height` does not fit in `usize`.
    InvalidSize {
        width: usize,
        height: usize,
    },
}

impl core::fmt::Display for JsonError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            JsonError::Serialize(e) => write!(f, "Serialization error: {e}"),
            JsonError::Deserialize(e) => write!(f, "Deserialization error: {e}"),
            JsonError::InvalidType(msg) => write!(f, "Invalid maze type: {msg}"),
            JsonError::InvalidVersion(v) => write!(f, "Unsupported version: {v}"),
            JsonError::InvalidCellCount { expected, got } => {
                write!(f, "Invalid cell count: expected {expected}, got {got}")
            }
            JsonError::InvalidSize { width, height } => {
                write!(f, "Invalid size: {width} × {height} cells overflow")
            }
        }
    }
}

impl core::error::Error for JsonError {}

impl From<serde_json::Error> for JsonError {
    fn from(e: serde_json::Error) -> Self {
        JsonError::Deserialize(e)
    }
}

pub trait ToJson {
    fn to_json(&self) -> Result<String, JsonError>;
}

pub trait FromJson: Sized {
    fn from_json(json: &str) -> Result<Self, JsonError>;
}

impl ToJson for Wall4Grid {
    fn to_json(&self) -> Result<String, JsonError> {
        encode(self)
    }
}

impl FromJson for Wall4Grid {
    fn from_json(json: &str) -> Result<Self, JsonError> {
        decode(json)
    }
}

impl ToJson for Wall6Grid {
    fn to_json(&self) -> Result<String, JsonError> {
        encode(self)
    }
}

impl FromJson for Wall6Grid {
    fn from_json(json: &str) -> Result<Self, JsonError> {
        decode(json)
    }
}

/// Writes `grid` as a version 1 JSON maze.
fn encode<T: WallCells>(grid: &T) -> Result<String, JsonError> {
    let (width, height) = grid.size();
    let maze = MazeJson {
        version: 1,
        maze_type: T::NAME.into(),
        width,
        height,
        cells: grid.cells(),
    };
    serde_json::to_string(&maze).map_err(JsonError::Serialize)
}

/// Reads a grid of type `T`, refusing another version or type, or anything but one byte
/// per cell.
fn decode<T: WallCells>(json: &str) -> Result<T, JsonError> {
    let maze: MazeJson = serde_json::from_str(json).map_err(JsonError::Deserialize)?;
    if maze.version != 1 {
        return Err(JsonError::InvalidVersion(maze.version));
    }
    if maze.maze_type != T::NAME {
        return Err(JsonError::InvalidType(maze.maze_type));
    }

    decode_cells(maze.width, maze.height, &maze.cells).map_err(|e| match e {
        CellError::Size => JsonError::InvalidSize {
            width: maze.width,
            height: maze.height,
        },
        CellError::Count { expected, got } => JsonError::InvalidCellCount { expected, got },
        CellError::Byte(_) => JsonError::InvalidType(e.to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generators::RecursiveBacktracker4;

    #[test]
    fn roundtrip_square_json() {
        let maze = RecursiveBacktracker4::new_from_seed(42).generate(10, 10);
        let json = maze.to_json().unwrap();
        let restored = Wall4Grid::from_json(&json).unwrap();

        assert_eq!(maze.width(), restored.width());
        assert_eq!(maze.height(), restored.height());
        for coord in maze.coords() {
            assert_eq!(maze[coord], restored[coord]);
        }
    }

    #[test]
    fn json_contains_expected_fields() {
        let maze = RecursiveBacktracker4::new_from_seed(42).generate(5, 5);
        let json = maze.to_json().unwrap();
        let parsed: MazeJson = serde_json::from_str(&json).unwrap();

        assert_eq!(parsed.version, 1);
        assert_eq!(parsed.maze_type, "square");
        assert_eq!(parsed.width, 5);
        assert_eq!(parsed.height, 5);
        assert_eq!(parsed.cells.len(), 25);
    }

    #[test]
    fn overflowing_size_returns_error() {
        let json =
            r#"{"version":1,"type":"square","width":4294967296,"height":4294967296,"cells":[]}"#;
        assert!(matches!(
            Wall4Grid::from_json(json),
            Err(JsonError::InvalidSize { .. })
        ));
    }

    #[test]
    #[cfg(feature = "serde")]
    fn serde_refuses_grids_whose_walls_do_not_fill_them() {
        assert!(serde_json::from_str::<Wall4Grid>(r#"{"width":5,"height":5,"walls":[]}"#).is_err());
        assert!(
            serde_json::from_str::<Wall6Grid>(r#"{"width":1,"height":2,"walls":[0]}"#).is_err()
        );

        let grid = Wall4Grid::new(3, 2);
        let json = serde_json::to_string(&grid).unwrap();
        assert_eq!(serde_json::from_str::<Wall4Grid>(&json).unwrap(), grid);
    }

    #[test]
    fn wrong_cell_count_returns_error() {
        let json = r#"{"version":1,"type":"hex","width":2,"height":2,"cells":[0,0,0]}"#;
        assert!(matches!(
            Wall6Grid::from_json(json),
            Err(JsonError::InvalidCellCount {
                expected: 4,
                got: 3
            })
        ));
    }

    #[test]
    #[cfg(feature = "generator-hex-recursive-backtracker")]
    fn hex_json_roundtrip() {
        use crate::generators::RecursiveBacktracker6;
        let maze = RecursiveBacktracker6::new_from_seed(42).generate(5, 5);
        let json = maze.to_json().unwrap();
        let restored = Wall6Grid::from_json(&json).unwrap();

        assert_eq!(maze.width(), restored.width());
        assert_eq!(maze.height(), restored.height());
        for coord in maze.coords() {
            assert_eq!(*maze.get(coord).unwrap(), *restored.get(coord).unwrap());
        }
    }
}
