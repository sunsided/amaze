//! Undo and redo across generator, seed and parameter changes.
//!
//! Every regeneration records the generator and settings it ran with. Undo steps back to
//! the previous pair and redo forward again; a new change after an undo drops the redo
//! branch, as in an editor.

use std::collections::VecDeque;

use amaze::registry::Settings;

use crate::state::Choice;

/// Most steps kept for undo.
const DEPTH: usize = 100;

/// A generator and the settings it ran with.
pub(crate) type Snapshot = (Choice, Settings);

/// The undo and redo stacks.
#[derive(Debug, Clone, Default)]
pub(crate) struct History {
    /// Earlier snapshots, oldest first.
    past: VecDeque<Snapshot>,
    /// Snapshots undone, the next redo last.
    future: Vec<Snapshot>,
    /// The snapshot on the canvas; `None` before the first regeneration.
    current: Option<Snapshot>,
}

impl History {
    /// Records that the canvas now shows `snapshot`. Recording the current snapshot again
    /// changes nothing.
    pub(crate) fn record(&mut self, snapshot: Snapshot) {
        if self.current.as_ref() == Some(&snapshot) {
            return;
        }

        if let Some(previous) = self.current.replace(snapshot) {
            self.push_past(previous);
            self.future.clear();
        }
    }

    /// Appends `snapshot` to the undo stack, dropping the oldest step beyond [`DEPTH`].
    fn push_past(&mut self, snapshot: Snapshot) {
        self.past.push_back(snapshot);
        if self.past.len() > DEPTH {
            self.past.pop_front();
        }
    }

    /// Steps back; returns the snapshot to show, if there is an earlier one.
    pub(crate) fn undo(&mut self) -> Option<Snapshot> {
        let previous = self.past.pop_back()?;
        if let Some(current) = self.current.replace(previous.clone()) {
            self.future.push(current);
        }

        Some(previous)
    }

    /// Steps forward again; returns the snapshot to show, if one was undone.
    pub(crate) fn redo(&mut self) -> Option<Snapshot> {
        let next = self.future.pop()?;
        if let Some(current) = self.current.replace(next.clone()) {
            self.push_past(current);
        }

        Some(next)
    }

    /// Returns whether there is something to undo.
    pub(crate) fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    /// Returns whether there is something to redo.
    pub(crate) fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }
}

/// Tests of the history.
#[cfg(test)]
mod tests {
    use super::*;

    /// Returns a snapshot of the first generator with `seed`.
    fn at(seed: u64) -> Snapshot {
        let choice = Choice::all()[0];
        (choice, choice.default_settings(seed))
    }

    /// Undo walks back, redo walks forward, and a new change drops the redo branch.
    #[test]
    fn undo_redo_and_branching() {
        let mut history = History::default();
        for seed in 1..=3 {
            history.record(at(seed));
        }

        assert_eq!(history.undo(), Some(at(2)));
        assert_eq!(history.undo(), Some(at(1)));
        assert_eq!(history.undo(), None);
        assert_eq!(history.redo(), Some(at(2)));

        history.record(at(9));
        assert!(!history.can_redo());
        assert_eq!(history.undo(), Some(at(2)));
    }

    /// Recording the snapshot already shown adds no step.
    #[test]
    fn repeats_are_not_recorded() {
        let mut history = History::default();
        history.record(at(1));
        history.record(at(1));

        assert!(!history.can_undo());
    }
}
