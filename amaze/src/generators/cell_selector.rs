//! Strategies that pick the next frontier cell of a growing-tree generator.

use rand::{Rng, RngExt};

/// Picks the frontier cell that a growing-tree generator continues from.
///
/// The choice sets the character of the maze: the newest cell gives long corridors like a
/// recursive backtracker, a random cell gives short dead ends like Prim's algorithm.
pub trait CellSelector {
    /// Returns an index in `0..frontier_len` into the frontier list.
    ///
    /// The frontier list is in insertion order, so index `0` is the oldest cell and
    /// `frontier_len - 1` is the newest. `frontier_len` must not be `0`.
    fn select<R: Rng>(&self, rng: &mut R, frontier_len: usize) -> usize;
}

/// Always picks the newest frontier cell. Gives long, winding corridors.
#[derive(Debug, Copy, Clone, Default)]
pub struct NewestCell;

impl CellSelector for NewestCell {
    fn select<R: Rng>(&self, _rng: &mut R, frontier_len: usize) -> usize {
        frontier_len - 1
    }
}

/// Always picks the oldest frontier cell. Gives long, straight corridors.
#[derive(Debug, Copy, Clone, Default)]
pub struct OldestCell;

impl CellSelector for OldestCell {
    fn select<R: Rng>(&self, _rng: &mut R, _frontier_len: usize) -> usize {
        0
    }
}

/// Picks a uniformly random frontier cell. Gives many short dead ends.
#[derive(Debug, Copy, Clone, Default)]
pub struct RandomCell;

impl CellSelector for RandomCell {
    fn select<R: Rng>(&self, rng: &mut R, frontier_len: usize) -> usize {
        rng.random_range(0..frontier_len)
    }
}

/// Picks the newest frontier cell with a set probability, else a random one.
///
/// Mixes the corridors of [`NewestCell`] with the dead ends of [`RandomCell`].
#[derive(Debug, Copy, Clone)]
pub struct MixedCell {
    /// Probability of picking the newest cell, in `0.0..=1.0`. Values outside the range are
    /// clamped. The default is `0.5`.
    pub newest_probability: f64,
}

impl Default for MixedCell {
    fn default() -> Self {
        Self {
            newest_probability: 0.5,
        }
    }
}

impl CellSelector for MixedCell {
    fn select<R: Rng>(&self, rng: &mut R, frontier_len: usize) -> usize {
        if rng.random_bool(self.newest_probability.clamp(0.0, 1.0)) {
            frontier_len - 1
        } else {
            rng.random_range(0..frontier_len)
        }
    }
}
