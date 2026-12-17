//! Recording the steps of a registered generator, for animation.

use crate::dungeon::{DungeonGenerationStep, DungeonGenerationVisitor};
use crate::generators::{CellStep, CellVisitor};
use crate::prelude_alloc::*;

/// The steps a generator reported while it ran: maze steps on the cells of a square grid,
/// numbered row by row, or dungeon steps on tiles.
///
/// A trace that is off records nothing, so [`super::Generator::generate`] pays nothing for
/// it. A recording trace stops at its budget and marks itself truncated, which bounds the
/// memory a large map can claim.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Trace {
    /// How many steps may be recorded in all; `0` for a trace that is off.
    budget: usize,
    /// Whether steps were dropped because the budget ran out.
    truncated: bool,
    /// The maze steps, in order.
    maze: Vec<CellStep>,
    /// The dungeon steps, in order.
    dungeon: Vec<DungeonGenerationStep>,
}

impl Trace {
    /// Returns a trace that records nothing.
    #[must_use]
    pub const fn off() -> Self {
        Self {
            budget: 0,
            truncated: false,
            maze: Vec::new(),
            dungeon: Vec::new(),
        }
    }

    /// Returns a trace that records up to `budget` steps.
    #[must_use]
    pub const fn recording(budget: usize) -> Self {
        Self {
            budget,
            truncated: false,
            maze: Vec::new(),
            dungeon: Vec::new(),
        }
    }

    /// Returns whether steps were dropped because the budget ran out.
    #[must_use]
    pub const fn is_truncated(&self) -> bool {
        self.truncated
    }

    /// Returns the maze steps. Cells are numbered row by row, `y * width + x`.
    #[must_use]
    pub fn maze_steps(&self) -> &[CellStep] {
        &self.maze
    }

    /// Returns the dungeon steps.
    #[must_use]
    pub fn dungeon_steps(&self) -> &[DungeonGenerationStep] {
        &self.dungeon
    }

    /// Returns whether one more step fits the budget, and marks the trace truncated when
    /// a recording trace is full.
    fn admit(&mut self) -> bool {
        let fits = self.maze.len() + self.dungeon.len() < self.budget;
        self.truncated |= self.budget > 0 && !fits;

        fits
    }
}

impl CellVisitor for Trace {
    fn on_step(&mut self, step: CellStep) {
        if self.admit() {
            self.maze.push(step);
        }
    }
}

impl DungeonGenerationVisitor for Trace {
    fn on_step(&mut self, step: &DungeonGenerationStep) {
        if self.admit() {
            self.dungeon.push(step.clone());
        }
    }
}
