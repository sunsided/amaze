//! Rewrite rules: rectangular input and output patterns, in every orientation.

use crate::prelude_alloc::*;
/// A rewrite rule in one orientation: where `input` matches, `output` is written.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Rule {
    /// Pattern width.
    pub width: usize,
    /// Pattern height.
    pub height: usize,
    /// Value index each cell must hold, row by row; `None` matches anything.
    pub input: Vec<Option<u8>>,
    /// Value index to write in each cell, row by row; `None` leaves it.
    pub output: Vec<Option<u8>>,
}

impl Rule {
    /// Returns the rule rotated a quarter turn.
    fn rotated(&self) -> Self {
        let turn = |cells: &[Option<u8>]| -> Vec<Option<u8>> {
            (0..self.width * self.height)
                .map(|i| {
                    let (x, y) = (i % self.height, i / self.height);
                    cells[(self.height - 1 - x) * self.width + y]
                })
                .collect()
        };

        Self {
            width: self.height,
            height: self.width,
            input: turn(&self.input),
            output: turn(&self.output),
        }
    }

    /// Returns the rule mirrored left to right.
    fn mirrored(&self) -> Self {
        let mirror = |cells: &[Option<u8>]| -> Vec<Option<u8>> {
            (0..self.width * self.height)
                .map(|i| cells[(i / self.width) * self.width + self.width - 1 - i % self.width])
                .collect()
        };

        Self {
            width: self.width,
            height: self.height,
            input: mirror(&self.input),
            output: mirror(&self.output),
        }
    }

    /// Returns the distinct rotations and reflections of the rule.
    pub(super) fn variants(&self) -> Vec<Self> {
        let mut all: Vec<Self> = Vec::new();
        let mut current = self.clone();
        for _ in 0..4 {
            for candidate in [current.clone(), current.mirrored()] {
                if !all.contains(&candidate) {
                    all.push(candidate);
                }
            }

            current = current.rotated();
        }

        all
    }

    /// Returns whether the rule matches with its top-left at `(x, y)` and would change
    /// something there.
    pub(super) fn matches(&self, grid: &[u8], width: usize, x: usize, y: usize) -> bool {
        let mut changes = false;
        for i in 0..self.width * self.height {
            let cell = grid[(y + i / self.width) * width + x + i % self.width];
            if self.input[i].is_some_and(|value| value != cell) {
                return false;
            }

            changes |= self.output[i].is_some_and(|value| value != cell);
        }

        changes
    }

    /// Writes the output with its top-left at `(x, y)`.
    pub(super) fn apply(&self, grid: &mut [u8], width: usize, x: usize, y: usize) {
        for (i, value) in self.output.iter().enumerate() {
            if let Some(value) = *value {
                grid[(y + i / self.width) * width + x + i % self.width] = value;
            }
        }
    }

    /// Returns the grid cells the rule covers with its top-left at `(x, y)`.
    pub(super) fn cells(
        &self,
        width: usize,
        x: usize,
        y: usize,
    ) -> impl Iterator<Item = usize> + '_ {
        (0..self.width * self.height)
            .map(move |i| (y + i / self.width) * width + x + i % self.width)
    }
}
