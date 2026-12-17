//! Paths that follow a coarse sketch.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use super::ChiseledPath;
use crate::topology::{SquareTopology, Topology};

/// A winding sketch from the top-left to the bottom-right, 8 × 7 blocks, for
/// [`SketchPath::parse`].
pub const WINDING: &str = "\
S###....
...#....
...####.
......#.
..#####.
..#.....
..#####G
";

/// Why a sketch cannot be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SketchError {
    /// The sketch has no cells, or its lines differ in length.
    Shape,
    /// The sketch lacks exactly one `S` and one `G`.
    Endpoints,
    /// The scale is zero.
    Scale,
}

impl core::fmt::Display for SketchError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Shape => write!(f, "the sketch is empty or ragged"),
            Self::Endpoints => write!(f, "the sketch needs exactly one S and one G"),
            Self::Scale => write!(f, "the scale must be at least 1"),
        }
    }
}

impl core::error::Error for SketchError {}

/// A winding path that follows a coarse sketch, the goal of Scurti and Verbrugge's
/// *Generating Paths with WFC* (2018): each sketch cell becomes a `scale` × `scale` block,
/// and a [`ChiseledPath`] carves a random path from the `S` block to the `G` block
/// through the blocks the sketch marks. The path is simple, never touches itself, and
/// always exists when the marked blocks join `S` to `G`.
///
/// Wave Function Collapse with path tiles (dead ends only at the endpoints, so the road
/// leaving the start must end at the goal) solved only 15–26 % of attempts on winding
/// sketches, since its local propagation cannot see the global path constraint; chiseling
/// solves every one.
///
/// # Examples
///
/// ```
/// use amaze::chisel::SketchPath;
///
/// let sketch = SketchPath::parse("S##.\n..#.\n..##\n...G\n", 4)?;
/// let roads = sketch.generate(1).unwrap();
/// assert_eq!(roads.len(), 16 * 16);
/// assert_eq!(roads[sketch.start()].count_ones(), 1);
/// # Ok::<(), amaze::chisel::SketchError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SketchPath {
    /// The map the path is carved on.
    grid: SquareTopology,
    /// Whether each map cell lies in a block the sketch marks.
    allowed: Vec<bool>,
    /// The map cell where the path starts: the middle of the `S` block.
    start: usize,
    /// The map cell where the path ends: the middle of the `G` block.
    goal: usize,
}

impl SketchPath {
    /// Reads a sketch of lines where `S` marks the start, `G` the goal, `.` or a space
    /// empty ground, and any other character the path's way; each character becomes a
    /// `scale` × `scale` block.
    ///
    /// # Errors
    ///
    /// [`SketchError::Shape`] for an empty or ragged sketch, [`SketchError::Endpoints`]
    /// unless there is exactly one `S` and one `G`, and [`SketchError::Scale`] for a zero
    /// scale.
    pub fn parse(sketch: &str, scale: usize) -> Result<Self, SketchError> {
        if scale == 0 {
            return Err(SketchError::Scale);
        }

        let rows: Vec<Vec<char>> = sketch
            .lines()
            .filter(|l| !l.is_empty())
            .map(|l| l.chars().collect())
            .collect();
        let columns = rows.first().map_or(0, Vec::len);
        if columns == 0 || rows.iter().any(|r| r.len() != columns) {
            return Err(SketchError::Shape);
        }

        let (start, goal) = (find(&rows, 'S')?, find(&rows, 'G')?);
        let (width, height) = (columns * scale, rows.len() * scale);
        let allowed = (0..width * height)
            .map(|cell| !matches!(rows[cell / width / scale][cell % width / scale], '.' | ' '))
            .collect();
        let middle =
            |(x, y): (usize, usize)| (y * scale + scale / 2) * width + x * scale + scale / 2;

        Ok(Self {
            grid: SquareTopology::new(width, height),
            allowed,
            start: middle(start),
            goal: middle(goal),
        })
    }

    /// Returns the width of the generated map in cells.
    #[must_use]
    pub const fn width(&self) -> usize {
        self.grid.width()
    }

    /// Returns the height of the generated map in cells.
    #[must_use]
    pub const fn height(&self) -> usize {
        self.grid.height()
    }

    /// Returns the cell, row by row, where the path starts.
    #[must_use]
    pub const fn start(&self) -> usize {
        self.start
    }

    /// Returns the cell, row by row, where the path ends.
    #[must_use]
    pub const fn goal(&self) -> usize {
        self.goal
    }

    /// Returns the road mask of every cell, row by row: bit 0 (north), 1 (east), 2 (south)
    /// and 3 (west) are set where the path leaves the cell that way, and 0 off the path.
    /// `None` when the marked blocks do not join `S` to `G`.
    #[must_use]
    pub fn generate(&self, seed: u64) -> Option<Vec<u8>> {
        let open = ChiseledPath::new(&self.grid, self.start, self.goal, seed)
            .with_region(self.allowed.clone())
            .carve()?;

        Some(
            self.grid
                .cells()
                .map(|cell| {
                    let exits = self
                        .grid
                        .neighbour_slots(cell)
                        .filter(|&(_, next)| open[cell] && open[next]);
                    // SquareTopology's slots 0 to 3 are north, east, south and west, the
                    // bit order of CityGrid::road_mask.
                    exits.fold(0, |mask, (slot, _)| mask | 1 << slot)
                })
                .collect(),
        )
    }
}

/// Returns the position of the only `mark` in `rows`.
fn find(rows: &[Vec<char>], mark: char) -> Result<(usize, usize), SketchError> {
    let mut found = rows.iter().enumerate().flat_map(|(y, row)| {
        row.iter()
            .enumerate()
            .filter(move |&(_, &c)| c == mark)
            .map(move |(x, _)| (x, y))
    });

    match (found.next(), found.next()) {
        (Some(at), None) => Ok(at),
        _ => Err(SketchError::Endpoints),
    }
}
