//! Chunk-local infinite worlds: any chunk is generated on its own, from the seed and its
//! coordinates, and chunks always fit together.

mod rewire;
#[cfg(test)]
mod tests;

use crate::collections::HashMap;
use crate::dungeon::{DungeonGrid, TileType};
use crate::generators::{MazeGenerator, Wilson};
use crate::grid_coord_2d::GridCoord2D;
use crate::topology::SquareTopology;

/// An endless maze made of square chunks, each a function of the seed and its own
/// coordinates only, after the locality condition of Najafgholizadeh and Afsharchi,
/// *Infinite Worlds from One Example: What Local Generators Must Share* (2026).
///
/// A chunk of `cells × cells` maze cells is `2 · cells` tiles on a side. Cell `(i, j)` is
/// the floor tile `(2i, 2j)`; the tile east of it opens when the two cells are joined,
/// and so does the tile south of it. Inside a chunk the cells form a uniform spanning
/// tree (Wilson), in which a few passages move so that no crossing looks like a swastika,
/// whatever the neighbouring chunks hold. Across the east and the south edge, exactly one door opens, at a row or
/// column hashed from the seed and that edge alone, so both chunks that share an edge
/// agree on it without seeing each other. Each chunk is connected inside and joined to
/// all four neighbours, so the whole world is one region; loops run only between chunks.
///
/// # Examples
///
/// ```
/// use amaze::infinite::InfiniteMaze;
///
/// let world = InfiniteMaze::new(7);
/// let far = world.chunk(-1_000_000, 42);
/// assert_eq!(far, world.chunk(-1_000_000, 42));
/// // 64 cells, 63 tree passages, and the doors east and south.
/// assert_eq!(far.floor_count(), 64 + 63 + 2);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InfiniteMaze {
    /// Seed of the whole world.
    seed: u64,
    /// Maze cells per chunk side, at least 1.
    cells: usize,
}

impl InfiniteMaze {
    /// Creates a world with chunks of 8 × 8 cells (16 × 16 tiles).
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self { seed, cells: 8 }
    }

    /// Sets the maze cells per chunk side; at least 1.
    #[must_use]
    pub fn with_chunk_cells(mut self, cells: usize) -> Self {
        self.cells = cells.max(1);
        self
    }

    /// Returns the side of a chunk in tiles.
    #[must_use]
    pub const fn chunk_tiles(&self) -> usize {
        2 * self.cells
    }

    /// Generates chunk `(cx, cy)`. Its tile `(x, y)` is world tile
    /// `(cx · chunk_tiles() + x, cy · chunk_tiles() + y)`.
    #[must_use]
    pub fn chunk(&self, cx: i64, cy: i64) -> DungeonGrid {
        let mut framed = self.framed_chunk(cx, cy);
        rewire::break_pinwheels(&mut framed);

        let mut grid = DungeonGrid::new(self.chunk_tiles(), self.chunk_tiles());
        for tile in framed.floor_iter().filter(|tile| tile.x > 0 && tile.y > 0) {
            grid.set(GridCoord2D::new(tile.x - 1, tile.y - 1), TileType::Floor);
        }

        grid
    }

    /// Generates the spanning tree of chunk `(cx, cy)` with all four doors. The doors north
    /// and west belong to the neighbours, so an extra row and column hold them, and cell
    /// `(i, j)` is the tile `(2i + 1, 2j + 1)`.
    fn framed_chunk(&self, cx: i64, cy: i64) -> DungeonGrid {
        let n = self.cells;
        let mut grid = DungeonGrid::new(2 * n + 1, 2 * n + 1);
        let tree = Wilson::new(self.hash(cx, cy, 0)).generate(SquareTopology::new(n, n));
        let mut open = |x: usize, y: usize| grid.set(GridCoord2D::new(x, y), TileType::Floor);

        for cell in 0..n * n {
            let (x, y) = (2 * (cell % n) + 1, 2 * (cell / n) + 1);
            open(x, y);
            for next in tree.open_neighbours(cell) {
                if next == cell + 1 {
                    open(x + 1, y);
                } else if next == cell + n {
                    open(x, y + 1);
                }
            }
        }

        open(2 * n, 2 * self.door(cx, cy, 1) + 1);
        open(2 * self.door(cx, cy, 2) + 1, 2 * n);
        open(0, 2 * self.door(cx.wrapping_sub(1), cy, 1) + 1);
        open(2 * self.door(cx, cy.wrapping_sub(1), 2) + 1, 0);

        grid
    }

    /// Generates the `width × height` tiles whose top-left corner is world tile
    /// `(x, y)`, from the chunks it overlaps.
    ///
    /// # Panics
    ///
    /// Does not panic in practice: the chunk side always fits an `i64`.
    #[must_use]
    pub fn window(&self, x: i64, y: i64, width: usize, height: usize) -> DungeonGrid {
        let side = i64::try_from(self.chunk_tiles()).expect("chunk sides are small");
        let mut grid = DungeonGrid::new(width, height);
        // The chunks of the current chunk row, so each chunk is generated once.
        let mut chunk_row: Option<i64> = None;
        let mut chunks: HashMap<i64, DungeonGrid> = HashMap::new();
        for row in 0..height {
            for column in 0..width {
                let (wx, wy) = (x + to_i64(column), y + to_i64(row));
                let (cx, cy) = (wx.div_euclid(side), wy.div_euclid(side));
                if chunk_row != Some(cy) {
                    chunk_row = Some(cy);
                    chunks.clear();
                }

                let chunk = chunks.entry(cx).or_insert_with(|| self.chunk(cx, cy));
                let local = GridCoord2D::new(
                    usize::try_from(wx.rem_euclid(side)).expect("in the chunk"),
                    usize::try_from(wy.rem_euclid(side)).expect("in the chunk"),
                );
                if chunk.is_floor(local) {
                    grid.set(GridCoord2D::new(column, row), TileType::Floor);
                }
            }
        }

        grid
    }

    /// Returns the row (`side` 1, east edge) or column (`side` 2, south edge) of the door
    /// out of chunk `(cx, cy)`, in cells.
    fn door(&self, cx: i64, cy: i64, side: u64) -> usize {
        let cells = u64::try_from(self.cells).expect("chunk sides are small");

        usize::try_from(self.hash(cx, cy, side) % cells).expect("below the cell count")
    }

    /// Mixes the seed, a chunk's coordinates and a tag into well-spread bits (`SplitMix64`).
    #[expect(clippy::cast_sign_loss, reason = "the bits are hashed, not the value")]
    fn hash(&self, cx: i64, cy: i64, tag: u64) -> u64 {
        let mut z = self.seed;
        for part in [cx as u64, cy as u64, tag] {
            z = (z ^ part).wrapping_add(0x9E37_79B9_7F4A_7C15);
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^= z >> 31;
        }

        z
    }
}

/// Converts a window offset to a world coordinate step.
fn to_i64(value: usize) -> i64 {
    i64::try_from(value).expect("window sizes fit in i64")
}
