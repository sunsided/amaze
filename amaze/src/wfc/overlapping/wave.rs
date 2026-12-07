//! The wave of an overlapping model: which patterns each position may still hold.

use super::OFFSETS;
use crate::wfc::Candidate;
use rand::RngExt;
use rand::rngs::StdRng;
use std::collections::BinaryHeap;

/// The possible patterns of every position, with AC-4 support counts and running entropy
/// sums, so that a ban, a pick and a contradiction check each cost constant or log time.
pub(super) struct Wave<'m> {
    /// Positions per row.
    columns: usize,
    /// Rows of positions.
    rows: usize,
    /// Pattern weights.
    weights: &'m [f64],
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
    /// Sum of the weights of the patterns still allowed at each position.
    sums: Vec<f64>,
    /// Sum of `w ln w` over the patterns still allowed at each position.
    log_sums: Vec<f64>,
    /// Seeded noise per position that breaks entropy ties.
    noise: Vec<f64>,
    /// Undecided positions by entropy plus noise; an entry is stale once the position's
    /// count of patterns left has changed.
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

        let total: f64 = weights.iter().sum();
        let total_log = weights
            .iter()
            .fold(0.0, |log, &w: &f64| w.mul_add(w.ln(), log));
        let mut wave = Self {
            columns,
            rows,
            weights,
            propagator,
            allowed: vec![true; positions * patterns],
            remaining: vec![patterns; positions],
            supports,
            pending: Vec::new(),
            sums: vec![total; positions],
            log_sums: vec![total_log; positions],
            noise: (0..positions)
                .map(|_| rng.random_range(0.0..1e-6))
                .collect(),
            heap: BinaryHeap::new(),
            contradiction: false,
        };
        wave.refill();

        wave
    }

    /// Collapses and propagates until every position holds one pattern; returns them, or
    /// `None` on a contradiction.
    pub(super) fn run(&mut self, rng: &mut StdRng) -> Option<Vec<usize>> {
        loop {
            let Some(position) = self.lowest_entropy() else {
                let patterns = self.weights.len();
                return Some(
                    (0..self.remaining.len())
                        .map(|p| {
                            (0..patterns)
                                .find(|&t| self.allowed[p * patterns + t])
                                .unwrap_or(0)
                        })
                        .collect(),
                );
            };

            self.collapse(position, rng);
            if !self.propagate() {
                return None;
            }
        }
    }

    /// Returns the undecided position of lowest weighted entropy, ties broken by noise.
    fn lowest_entropy(&mut self) -> Option<usize> {
        while let Some(candidate) = self.heap.pop() {
            if self.remaining[candidate.cell] as u64 == candidate.key {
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

    /// Puts `position` in the heap with its current entropy, if it is undecided.
    fn enqueue(&mut self, position: usize) {
        // Stale entries pile up with every ban; rebuilding past twice the positions keeps
        // the heap linear in the positions at amortised constant cost per ban.
        if self.heap.len() > 2 * self.remaining.len() {
            self.refill();
        } else {
            self.push(position);
        }
    }

    /// Pushes the heap entry of `position`, if it is undecided.
    fn push(&mut self, position: usize) {
        let remaining = self.remaining[position];
        if remaining > 1 {
            let (total, weighted_log) = (self.sums[position], self.log_sums[position]);
            // ln(Σw) − Σ(w ln w)/Σw equals −Σ p ln p for p = w/Σw.
            self.heap.push(Candidate {
                entropy: total.ln() - weighted_log / total + self.noise[position],
                cell: position,
                key: remaining as u64,
            });
        }
    }

    /// Keeps one pattern at `position`, drawn by weight, and bans the others.
    fn collapse(&mut self, position: usize, rng: &mut StdRng) {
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
        let chosen = chosen.unwrap_or(options[options.len() - 1]);

        for t in options.into_iter().filter(|&t| t != chosen) {
            self.ban(position, t);
        }
    }

    /// Forbids `pattern` at `position` and queues the ban for propagation.
    fn ban(&mut self, position: usize, pattern: usize) {
        let patterns = self.weights.len();
        let slot = position * patterns + pattern;
        if self.allowed[slot] {
            let weight = self.weights[pattern];
            self.allowed[slot] = false;
            self.remaining[position] -= 1;
            self.sums[position] -= weight;
            self.log_sums[position] -= weight * weight.ln();
            self.pending.push((position, pattern));
            if self.remaining[position] == 0 {
                self.contradiction = true;
            } else {
                self.enqueue(position);
            }
        }
    }

    /// Spreads the pending bans: a pattern next to a ban loses that support, and with no
    /// support left from some side it is banned too. Returns `false` when a position runs
    /// out of patterns.
    fn propagate(&mut self) -> bool {
        let patterns = self.weights.len();
        while let Some((position, pattern)) = self.pending.pop() {
            if self.contradiction {
                return false;
            }

            for (direction, &(dx, dy)) in OFFSETS.iter().enumerate() {
                let Some(neighbour) = self.neighbour(position, dx, dy) else {
                    continue;
                };

                for &other in &self.propagator[direction][pattern] {
                    let count = &mut self.supports[(neighbour * patterns + other) * 4 + direction];
                    *count = count.saturating_sub(1);
                    if *count == 0 {
                        self.ban(neighbour, other);
                    }
                }
            }
        }

        !self.contradiction
    }

    /// Returns the position at offset `(dx, dy)` from `position`, if inside.
    fn neighbour(&self, position: usize, dx: isize, dy: isize) -> Option<usize> {
        let x = (position % self.columns)
            .checked_add_signed(dx)
            .filter(|&x| x < self.columns)?;
        let y = (position / self.columns)
            .checked_add_signed(dy)
            .filter(|&y| y < self.rows)?;

        Some(y * self.columns + x)
    }
}
