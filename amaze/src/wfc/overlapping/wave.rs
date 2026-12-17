//! The wave of an overlapping model: which patterns each position may still hold.

use crate::collections::BinaryHeap;
use crate::prelude_alloc::*;
use crate::wfc::{Candidate, WfcError};
use rand::RngExt;
use rand::rngs::StdRng;

/// A choice to come back to: where the ban log stood before it, and the position and
/// pattern it chose.
#[derive(Debug, Clone, Copy)]
struct Choice {
    /// Length of the ban log before the choice.
    mark: usize,
    /// The collapsed position.
    position: usize,
    /// The pattern it was collapsed to.
    pattern: usize,
}

/// The possible patterns of every position, with AC-4 support counts and running entropy
/// sums, so that a ban, a pick and a contradiction check each cost constant or log time.
/// Every ban is logged, so that a contradiction undoes the latest choice instead of
/// starting over.
pub(super) struct Wave<'m> {
    /// Positions per row.
    columns: usize,
    /// Rows of positions.
    rows: usize,
    /// Pattern weights.
    weights: &'m [f64],
    /// `w ln w` of each pattern weight.
    weight_logs: Vec<f64>,
    /// For each offset and pattern, the patterns that may sit there.
    propagator: &'m [Vec<Vec<usize>>; 4],
    /// Whether each position may still hold each pattern; `positions × patterns`.
    allowed: Vec<bool>,
    /// Patterns still allowed at each position.
    remaining: Vec<usize>,
    /// For each position, pattern and offset, how many patterns at the neighbour across
    /// that offset still support it; `positions × patterns × 4`.
    supports: Vec<u32>,
    /// Bans not yet propagated.
    pending: Vec<(usize, usize)>,
    /// Every ban as its position and pattern, oldest first.
    log: Vec<(usize, usize)>,
    /// Sum of the weights of the patterns still allowed at each position.
    sums: Vec<f64>,
    /// Sum of `w ln w` over the patterns still allowed at each position.
    log_sums: Vec<f64>,
    /// Seeded noise per position that breaks entropy ties.
    noise: Vec<f64>,
    /// Number of changes to each position, which tells current heap entries from stale ones.
    stamps: Vec<u64>,
    /// Positions changed since the heap last saw them.
    touched: Vec<usize>,
    /// Whether each position is in `touched`.
    is_touched: Vec<bool>,
    /// Undecided positions by entropy plus noise; an entry is stale once its position has
    /// changed.
    heap: BinaryHeap<Candidate>,
    /// Whether some position has run out of patterns.
    contradiction: bool,
}

impl<'m> Wave<'m> {
    /// Creates a wave where every position may hold every pattern, with tie-breaking noise
    /// drawn from `rng`.
    pub(super) fn new(
        columns: usize,
        rows: usize,
        weights: &'m [f64],
        propagator: &'m [Vec<Vec<usize>>; 4],
        rng: &mut StdRng,
    ) -> Self {
        let patterns = weights.len();
        let positions = columns * rows;
        // Every position starts with the same counts, so one position's row is copied.
        let row: Vec<u32> = (0..patterns)
            .flat_map(|pattern| {
                // Supporters of `pattern` across `direction` are the patterns that accept
                // it from the opposite side.
                (0..4).map(move |direction| {
                    let count = propagator[(direction + 2) % 4][pattern].len();
                    u32::try_from(count).unwrap_or(u32::MAX)
                })
            })
            .collect();
        let supports = row.repeat(positions);

        let weight_logs: Vec<f64> = weights.iter().map(|&w| w * w.ln()).collect();
        let total: f64 = weights.iter().sum();
        let total_log = weights
            .iter()
            .fold(0.0, |log, &w: &f64| w.mul_add(w.ln(), log));
        let mut wave = Self {
            columns,
            rows,
            weights,
            weight_logs,
            propagator,
            allowed: vec![true; positions * patterns],
            remaining: vec![patterns; positions],
            supports,
            pending: Vec::new(),
            log: Vec::new(),
            sums: vec![total; positions],
            log_sums: vec![total_log; positions],
            noise: (0..positions)
                .map(|_| rng.random_range(0.0..1e-6))
                .collect(),
            stamps: vec![0; positions],
            touched: Vec::new(),
            is_touched: vec![false; positions],
            heap: BinaryHeap::new(),
            contradiction: false,
        };

        // A support count that starts at zero never drops to zero, so a pattern that accepts
        // nothing on some side is banned wherever that side has a position.
        for (side, accepted) in propagator.iter().enumerate() {
            for (pattern, _) in accepted.iter().enumerate().filter(|(_, a)| a.is_empty()) {
                for position in 0..positions {
                    if wave.neighbours(position)[side].is_some() {
                        wave.ban(position, pattern);
                    }
                }
            }
        }

        wave.refill();

        wave
    }

    /// Collapses and propagates until every position holds one pattern, and returns them.
    /// A contradiction undoes the latest choice and bans its pattern there. When failures
    /// come back before the search has got further than the last undo reached, each undoes
    /// twice as many choices as the one before, without a ban, so that the search leaves a
    /// region it cannot finish instead of trying every pattern of the latest positions.
    ///
    /// # Errors
    ///
    /// [`WfcError::Unsatisfiable`] when backtracking undid every choice,
    /// [`WfcError::BudgetExhausted`] after `budget` backtracks.
    pub(super) fn run(&mut self, budget: usize, rng: &mut StdRng) -> Result<Vec<usize>, WfcError> {
        let mut trail: Vec<Choice> = Vec::new();
        let (mut backtracks, mut jump, mut progress) = (0, 1, 0);
        let mut consistent = self.propagate();
        loop {
            if consistent {
                let Some(position) = self.lowest_entropy() else {
                    return Ok(self.chosen());
                };

                let pattern = self.pick(position, rng);
                trail.push(Choice {
                    mark: self.log.len(),
                    position,
                    pattern,
                });
                self.collapse(position, pattern);
                consistent = self.propagate();
                progress += 1;
                continue;
            }

            if trail.is_empty() {
                return Err(WfcError::Unsatisfiable);
            }

            backtracks += 1;
            if backtracks > budget {
                return Err(WfcError::BudgetExhausted);
            }

            jump = if progress <= jump {
                (jump * 2).min(trail.len())
            } else {
                1
            };
            progress = 0;
            let undone = trail.split_off(trail.len().saturating_sub(jump));
            let oldest = undone[0];
            self.undo(oldest.mark);
            // Only the latest choice is known to fail; an earlier one may be fine.
            if undone.len() == 1 {
                self.ban(oldest.position, oldest.pattern);
            }

            consistent = self.propagate();
        }
    }

    /// Returns the one pattern left at every position.
    fn chosen(&self) -> Vec<usize> {
        let patterns = self.weights.len();
        (0..self.remaining.len())
            .map(|p| {
                (0..patterns)
                    .find(|&t| self.allowed[p * patterns + t])
                    .unwrap_or(0)
            })
            .collect()
    }

    /// Returns the undecided position of lowest weighted entropy, ties broken by noise.
    fn lowest_entropy(&mut self) -> Option<usize> {
        while let Some(candidate) = self.heap.pop() {
            if self.stamps[candidate.cell] == candidate.key {
                return Some(candidate.cell);
            }
        }

        None
    }

    /// Rebuilds the heap from the undecided positions.
    fn refill(&mut self) {
        self.heap.clear();
        for position in 0..self.remaining.len() {
            self.push(position);
        }
    }

    /// Puts the positions changed since the last call in the heap with their entropies.
    fn flush(&mut self) {
        // Stale entries pile up with every change; rebuilding past twice the positions
        // keeps the heap linear in the positions at amortised constant cost per change.
        let rebuild = self.heap.len() + self.touched.len() > 2 * self.remaining.len();
        let mut touched = core::mem::take(&mut self.touched);
        for &position in &touched {
            self.is_touched[position] = false;
            if !rebuild {
                self.push(position);
            }
        }

        if rebuild {
            self.refill();
        }

        touched.clear();
        self.touched = touched;
    }

    /// Pushes the heap entry of `position`, if it is undecided.
    fn push(&mut self, position: usize) {
        if self.remaining[position] > 1 {
            let (total, weighted_log) = (self.sums[position], self.log_sums[position]);
            // ln(Σw) − Σ(w ln w)/Σw equals −Σ p ln p for p = w/Σw.
            self.heap.push(Candidate {
                entropy: total.ln() - weighted_log / total + self.noise[position],
                cell: position,
                key: self.stamps[position],
            });
        }
    }

    /// Marks `position` as changed.
    fn touch(&mut self, position: usize) {
        self.stamps[position] += 1;
        if !self.is_touched[position] {
            self.is_touched[position] = true;
            self.touched.push(position);
        }
    }

    /// Draws one of the patterns still allowed at `position` by weight.
    fn pick(&self, position: usize, rng: &mut StdRng) -> usize {
        let patterns = self.weights.len();
        let options: Vec<usize> = (0..patterns)
            .filter(|&t| self.allowed[position * patterns + t])
            .collect();
        let total: f64 = options.iter().map(|&t| self.weights[t]).sum();
        let mut roll = rng.random_range(0.0..total);
        let chosen = options.iter().copied().find(|&t| {
            roll -= self.weights[t];
            roll < 0.0
        });

        chosen.unwrap_or(options[options.len() - 1])
    }

    /// Keeps only `chosen` at `position` and bans the other patterns.
    fn collapse(&mut self, position: usize, chosen: usize) {
        for t in 0..self.weights.len() {
            if t != chosen {
                self.ban(position, t);
            }
        }
    }

    /// Forbids `pattern` at `position`, logs the ban and queues it for propagation.
    fn ban(&mut self, position: usize, pattern: usize) {
        let patterns = self.weights.len();
        let slot = position * patterns + pattern;
        if self.allowed[slot] {
            self.allowed[slot] = false;
            self.remaining[position] -= 1;
            self.sums[position] -= self.weights[pattern];
            self.log_sums[position] -= self.weight_logs[pattern];
            self.pending.push((position, pattern));
            self.log.push((position, pattern));
            self.touch(position);
            if self.remaining[position] == 0 {
                self.contradiction = true;
            }
        }
    }

    /// Allows `pattern` at `position` again and gives its neighbours back the support it
    /// took, reversing a propagated ban.
    fn unban(&mut self, position: usize, pattern: usize) {
        let patterns = self.weights.len();
        self.allowed[position * patterns + pattern] = true;
        self.remaining[position] += 1;
        self.sums[position] += self.weights[pattern];
        self.log_sums[position] += self.weight_logs[pattern];
        self.touch(position);
        self.adjust_supports(position, pattern, |count| *count += 1);
    }

    /// Reverses every ban logged since the log was `mark` entries long.
    fn undo(&mut self, mark: usize) {
        // Every logged ban must have taken its support before it gives it back.
        while let Some((position, pattern)) = self.pending.pop() {
            self.adjust_supports(position, pattern, |count| *count -= 1);
        }

        while self.log.len() > mark {
            let Some((position, pattern)) = self.log.pop() else {
                break;
            };

            self.unban(position, pattern);
        }

        self.contradiction = false;
    }

    /// Applies `change` to the support count that `pattern` at `position` gives each
    /// pattern next to it.
    fn adjust_supports(&mut self, position: usize, pattern: usize, change: impl Fn(&mut u32)) {
        let patterns = self.weights.len();
        for (direction, neighbour) in self.neighbours(position).into_iter().enumerate() {
            if let Some(neighbour) = neighbour {
                for &other in &self.propagator[direction][pattern] {
                    change(&mut self.supports[(neighbour * patterns + other) * 4 + direction]);
                }
            }
        }
    }

    /// Spreads the pending bans: a pattern next to a ban loses that support, and with no
    /// support left from some side it is banned too. Returns `false` when a position runs
    /// out of patterns.
    fn propagate(&mut self) -> bool {
        let patterns = self.weights.len();
        while !self.contradiction {
            let Some((position, pattern)) = self.pending.pop() else {
                break;
            };

            for (direction, neighbour) in self.neighbours(position).into_iter().enumerate() {
                let Some(neighbour) = neighbour else {
                    continue;
                };

                for &other in &self.propagator[direction][pattern] {
                    let count = &mut self.supports[(neighbour * patterns + other) * 4 + direction];
                    *count -= 1;
                    if *count == 0 {
                        self.ban(neighbour, other);
                    }
                }
            }
        }

        if self.contradiction {
            return false;
        }

        self.flush();
        true
    }

    /// Returns the position at each offset of [`super::OFFSETS`] from `position`, if inside.
    fn neighbours(&self, position: usize) -> [Option<usize>; 4] {
        // Runs for every ban, so it is written out rather than mapped over the offsets.
        let (x, y) = (position % self.columns, position / self.columns);
        [
            (x + 1 < self.columns).then(|| position + 1),
            (y + 1 < self.rows).then(|| position + self.columns),
            (x > 0).then(|| position - 1),
            (y > 0).then(|| position - self.columns),
        ]
    }
}
