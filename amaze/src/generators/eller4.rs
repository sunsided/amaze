//! Eller's algorithm on the square wall grid.

use crate::collections::BTreeMap;
use crate::generators::{
    GenerationStep, GenerationSteps, GenerationVisitor, MazeGenerator2D, VecGenerationVisitor,
};
use crate::grid_coord_2d::GridCoord2D;
use crate::prelude_alloc::*;
use crate::wall4_grid::Wall4Grid;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

/// Eller's maze generator on a [`Wall4Grid`].
///
/// Builds the maze one row at a time and keeps only the set ids of the current row, so
/// the extra memory is `O(width)`.
pub struct Eller4 {
    /// Seed of the random number generator. Every value, `0` included, is valid.
    rng_seed: u64,
}

#[cfg(feature = "std")]
impl Default for Eller4 {
    fn default() -> Self {
        Self::new_random()
    }
}

impl Eller4 {
    /// Generates a maze of `width` × `height` cells and records the steps of the run.
    ///
    /// A zero width or height gives an empty grid and only [`GenerationStep::Complete`].
    fn generate_with_steps(&self, width: usize, height: usize) -> (Wall4Grid, Vec<GenerationStep>) {
        let mut grid = Wall4Grid::new(width, height);
        let mut visitor = VecGenerationVisitor::default();
        if width == 0 || height == 0 {
            visitor.on_step(&GenerationStep::Complete);
            return (grid, visitor.into_steps());
        }

        for cell in grid.coords() {
            visitor.on_step(&GenerationStep::Visit { cell });
        }

        let mut rng = StdRng::seed_from_u64(self.rng_seed);
        let mut set_ids: Vec<usize> = (0..width).collect();
        let mut next_set_id = width;

        for y in 0..height {
            let last_row = y + 1 == height;
            join_row(&mut grid, &mut visitor, &mut rng, &mut set_ids, y, last_row);
            if last_row {
                continue;
            }

            set_ids = carry_down(
                &mut grid,
                &mut visitor,
                &mut rng,
                &set_ids,
                y,
                &mut next_set_id,
            );
        }

        visitor.on_step(&GenerationStep::Complete);
        (grid, visitor.into_steps())
    }
}

/// Joins neighbouring cells of row `y` that are in different sets.
///
/// On the last row every such pair is joined, so that the maze is connected. On the other
/// rows each pair is joined with a probability of one half. A join merges the set of the
/// east cell into the set of the west cell.
fn join_row(
    grid: &mut Wall4Grid,
    visitor: &mut VecGenerationVisitor,
    rng: &mut StdRng,
    set_ids: &mut [usize],
    y: usize,
    last_row: bool,
) {
    for x in 0..set_ids.len().saturating_sub(1) {
        let join = last_row || rng.random_bool(0.5);
        if join && set_ids[x] != set_ids[x + 1] {
            let a = GridCoord2D::new(x, y);
            let b = GridCoord2D::new(x + 1, y);
            grid.remove_wall_between(a, b);
            visitor.on_step(&GenerationStep::Carve { from: a, to: b });
            let from = set_ids[x + 1];
            let to = set_ids[x];
            for id in set_ids.iter_mut() {
                if *id == from {
                    *id = to;
                }
            }
        }
    }
}

/// Opens passages from row `y` down to row `y + 1` and returns the set ids of row `y + 1`.
///
/// Each set opens at least one passage down, so that no set is cut off. Each other cell
/// opens a passage down with a probability of 0.35. A cell below a passage keeps the set id
/// of the cell above it. Every other cell gets a new set id from `next_set_id`.
fn carry_down(
    grid: &mut Wall4Grid,
    visitor: &mut VecGenerationVisitor,
    rng: &mut StdRng,
    set_ids: &[usize],
    y: usize,
    next_set_id: &mut usize,
) -> Vec<usize> {
    let width = set_ids.len();
    let carry_down = pick_carry_down(rng, set_ids);
    let mut next_row = vec![0usize; width];
    for x in 0..width {
        if carry_down[x] {
            let a = GridCoord2D::new(x, y);
            let b = GridCoord2D::new(x, y + 1);
            grid.remove_wall_between(a, b);
            visitor.on_step(&GenerationStep::Carve { from: a, to: b });
            next_row[x] = set_ids[x];
        } else {
            next_row[x] = *next_set_id;
            *next_set_id += 1;
        }
    }

    next_row
}

/// Returns, for each column, whether its cell opens a passage down.
///
/// Sets are visited in ascending set id order. Each set forces one random member down,
/// then each member goes down with a probability of 0.35.
fn pick_carry_down(rng: &mut StdRng, set_ids: &[usize]) -> Vec<bool> {
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (x, set_id) in set_ids.iter().copied().enumerate() {
        groups.entry(set_id).or_default().push(x);
    }

    let mut carry_down = vec![false; set_ids.len()];
    for indices in groups.values() {
        let forced = indices[rng.random_range(0..indices.len())];
        carry_down[forced] = true;
        for &x in indices {
            if rng.random_bool(0.35) {
                carry_down[x] = true;
            }
        }
    }

    carry_down
}

impl MazeGenerator2D for Eller4 {
    fn new_from_seed(rng_seed: u64) -> Self {
        Self { rng_seed }
    }

    fn generate(&self, width: usize, height: usize) -> Wall4Grid {
        self.generate_with_steps(width, height).0
    }

    fn generate_steps(&self, width: usize, height: usize) -> GenerationSteps {
        GenerationSteps::new(self.generate_with_steps(width, height).1)
    }

    fn name(&self) -> &'static str {
        "eller"
    }

    fn description(&self) -> &'static str {
        "Row-by-row Eller's algorithm with O(width) memory"
    }
}
