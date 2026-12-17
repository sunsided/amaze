//! Fractal mazes: every cell of a maze holds a smaller maze.

use super::{CellStep, CellVisitor, MazeGenerator};
use crate::grid_coord_2d::GridCoord2D;
use crate::prelude_alloc::*;
use crate::topology::{CellId, PassageGrid, SquareTopology, Topology};
use rand::rngs::StdRng;
use rand::{Rng, RngExt, SeedableRng};

#[cfg(test)]
mod tests;

/// A fractal maze: a `block`×`block` maze whose cells each hold a `block`×`block` maze,
/// `levels` times over, so the finest maze is `block^levels` cells wide.
///
/// Each passage of a coarse maze becomes one passage, at a random position, between the
/// sub-mazes of its two cells. Every sub-maze is perfect and the coarse maze joins them as a
/// tree, so every level is a perfect maze. Zooming out of the finest maze shows the coarser
/// levels ([`levels`](Self::levels)).
///
/// The sub-mazes come from `make(seed)`, so any generator works; each block gets its own
/// seed.
///
/// # Examples
///
/// ```
/// use amaze::generators::{FractalMaze, Wilson};
///
/// let fractal = FractalMaze::new(5, 4, 3, Wilson::new);
/// let maze = fractal.generate();
/// assert_eq!(maze.topology().width(), 64);
/// assert!(maze.is_perfect());
/// ```
#[derive(Debug, Clone, Copy)]
pub struct FractalMaze<F> {
    /// Seed of the random number generator.
    seed: u64,
    /// Cells per side of every block. At least 1.
    block: usize,
    /// Number of nested levels. At least 1.
    levels: usize,
    /// Creates the generator of one block from its seed.
    make: F,
}

impl<G: MazeGenerator, F: Fn(u64) -> G> FractalMaze<F> {
    /// Creates a fractal maze of `levels` nested `block`×`block` mazes made by `make`; the
    /// same seed gives the same maze.
    ///
    /// # Panics
    ///
    /// Panics when `block` or `levels` is zero.
    #[must_use]
    pub fn new(seed: u64, block: usize, levels: usize, make: F) -> Self {
        assert!(
            block > 0 && levels > 0,
            "a fractal maze needs a block and a level"
        );

        Self {
            seed,
            block,
            levels,
            make,
        }
    }

    /// Returns the finest maze, `block^levels` cells wide and high.
    #[must_use]
    pub fn generate(&self) -> PassageGrid<SquareTopology> {
        self.generate_with(&mut ())
    }

    /// Returns the finest maze and reports the steps that build it from the level above:
    /// each sub-maze as its generator carves it, then the passages between sub-mazes, then
    /// [`CellStep::Complete`].
    ///
    /// # Panics
    ///
    /// Does not panic: [`FractalMaze::new`] rejects zero levels, so at least one level
    /// exists.
    pub fn generate_with<V: CellVisitor>(&self, visitor: &mut V) -> PassageGrid<SquareTopology> {
        let mut levels = self.build(visitor);
        visitor.on_step(CellStep::Complete);

        levels.pop().expect("at least one level")
    }

    /// Returns every level, coarsest first: level `i` is `block^(i + 1)` cells wide.
    #[must_use]
    pub fn levels(&self) -> Vec<PassageGrid<SquareTopology>> {
        self.build(&mut ())
    }

    /// Builds every level, coarsest first, reporting the steps of the finest to `visitor`.
    fn build<V: CellVisitor>(&self, visitor: &mut V) -> Vec<PassageGrid<SquareTopology>> {
        let mut rng = StdRng::seed_from_u64(self.seed);
        let first_seed = rng.next_u64();
        let mut levels = if self.levels == 1 {
            vec![self.block_maze(first_seed, visitor)]
        } else {
            vec![self.block_maze(first_seed, &mut ())]
        };

        for level in 1..self.levels {
            let coarse = &levels[level - 1];
            let finer = if level + 1 == self.levels {
                self.refine(coarse, &mut rng, visitor)
            } else {
                self.refine(coarse, &mut rng, &mut ())
            };
            levels.push(finer);
        }

        levels
    }

    /// Generates one `block`×`block` maze with the seed `seed`.
    fn block_maze<V: CellVisitor>(
        &self,
        seed: u64,
        visitor: &mut V,
    ) -> PassageGrid<SquareTopology> {
        let mut grid = PassageGrid::new(SquareTopology::new(self.block, self.block));
        (self.make)(seed).carve(&mut grid, visitor);

        grid
    }

    /// Replaces every cell of `coarse` by a sub-maze and joins the sub-maze of every coarse
    /// passage's cells through one random passage.
    fn refine<V: CellVisitor>(
        &self,
        coarse: &PassageGrid<SquareTopology>,
        rng: &mut StdRng,
        visitor: &mut V,
    ) -> PassageGrid<SquareTopology> {
        let side = coarse.topology().width() * self.block;
        let mut fine = PassageGrid::new(SquareTopology::new(side, side));
        for cell in coarse.topology().cells() {
            let origin = self.block_origin(coarse, cell);
            let mut placed = PlacedVisitor {
                fine: fine.topology(),
                block: self.block,
                origin,
                inner: visitor,
            };
            let sub = self.block_maze(rng.next_u64(), &mut placed);
            copy_block(&sub, &mut fine, origin);
        }

        for cell in coarse.topology().cells() {
            for slot in [SquareTopology::EAST, SquareTopology::SOUTH] {
                if coarse.is_open(cell, slot) {
                    let from =
                        self.door(coarse, &fine, cell, slot, rng.random_range(0..self.block));
                    fine.set_slot(from, slot, true);
                    let to = fine
                        .topology()
                        .neighbour(from, slot)
                        .expect("blocks are adjacent");
                    visitor.on_step(CellStep::Carve { from, to });
                }
            }
        }

        fine
    }

    /// Returns the top-left fine coordinate of the block of coarse `cell`.
    fn block_origin(&self, coarse: &PassageGrid<SquareTopology>, cell: CellId) -> GridCoord2D {
        let coord = coarse.topology().coord(cell);

        GridCoord2D::new(coord.x * self.block, coord.y * self.block)
    }

    /// Returns the fine cell at `offset` along the side `slot` (east or south) of the block
    /// of coarse `cell`.
    fn door(
        &self,
        coarse: &PassageGrid<SquareTopology>,
        fine: &PassageGrid<SquareTopology>,
        cell: CellId,
        slot: usize,
        offset: usize,
    ) -> CellId {
        let origin = self.block_origin(coarse, cell);
        let last = self.block - 1;
        let (dx, dy) = if slot == SquareTopology::EAST {
            (last, offset)
        } else {
            (offset, last)
        };

        fine.topology()
            .cell_at(GridCoord2D::new(origin.x + dx, origin.y + dy))
            .expect("the block lies inside the fine grid")
    }
}

/// Opens in `fine` the passages of the block maze `sub`, placed at `origin`.
fn copy_block(
    sub: &PassageGrid<SquareTopology>,
    fine: &mut PassageGrid<SquareTopology>,
    origin: GridCoord2D,
) {
    for cell in sub.topology().cells() {
        for slot in [SquareTopology::EAST, SquareTopology::SOUTH] {
            if sub.is_open(cell, slot) {
                let target = place(fine.topology(), origin, sub.topology().coord(cell));
                fine.set_slot(target, slot, true);
            }
        }
    }
}

/// Returns the fine cell at `coord` of a block placed at `origin`.
fn place(fine: &SquareTopology, origin: GridCoord2D, coord: GridCoord2D) -> CellId {
    fine.cell_at(GridCoord2D::new(origin.x + coord.x, origin.y + coord.y))
        .expect("the block lies inside the fine grid")
}

/// Forwards the steps of a block's generator with its cells moved into the fine grid.
struct PlacedVisitor<'a, V> {
    /// The fine grid.
    fine: &'a SquareTopology,
    /// Cells per side of the block.
    block: usize,
    /// Fine coordinate of the block's top-left cell.
    origin: GridCoord2D,
    /// The visitor that receives the moved steps.
    inner: &'a mut V,
}

impl<V: CellVisitor> PlacedVisitor<'_, V> {
    /// Returns the fine cell of block cell `cell`.
    fn map(&self, cell: CellId) -> CellId {
        let coord = GridCoord2D::new(cell % self.block, cell / self.block);

        place(self.fine, self.origin, coord)
    }
}

impl<V: CellVisitor> CellVisitor for PlacedVisitor<'_, V> {
    fn on_step(&mut self, step: CellStep) {
        let step = match step {
            CellStep::Visit { cell } => CellStep::Visit {
                cell: self.map(cell),
            },
            CellStep::Carve { from, to } => CellStep::Carve {
                from: self.map(from),
                to: self.map(to),
            },
            CellStep::Backtrack { to } => CellStep::Backtrack { to: self.map(to) },
            CellStep::AddToFrontier { cell } => CellStep::AddToFrontier {
                cell: self.map(cell),
            },
            CellStep::Complete => CellStep::Complete,
        };
        self.inner.on_step(step);
    }
}
