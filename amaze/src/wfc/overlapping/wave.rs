//! The wave of an overlapping model: which patterns each position may still hold.

use super::OFFSETS;
use rand::RngExt;
use rand::rngs::StdRng;

/// The possible patterns of every position, with AC-4 support counts.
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
}

impl<'m> Wave<'m> {
    /// Creates a wave where every position may hold every pattern.
    pub(super) fn new(
        columns: usize,
        rows: usize,
        weights: &'m [f64],
        propagator: &'m [Vec<Vec<usize>>; 4],
    ) -> Self {
        let patterns = weights.len();
        let positions = columns * rows;
        let mut supports = vec![0; positions * patterns * 4];
        for position in 0..positions {
            for pattern in 0..patterns {
                for direction in 0..4 {
                    // Supporters of `pattern` across `direction` are the patterns that
                    // accept it from the opposite side.
                    let count = propagator[(direction + 2) % 4][pattern].len();
                    supports[(position * patterns + pattern) * 4 + direction] =
                        u32::try_from(count).unwrap_or(u32::MAX);
                }
            }
        }

        Self {
            columns,
            rows,
            weights,
            propagator,
            allowed: vec![true; positions * patterns],
            remaining: vec![patterns; positions],
            supports,
            pending: Vec::new(),
        }
    }

    /// Collapses and propagates until every position holds one pattern; returns them, or
    /// `None` on a contradiction.
    pub(super) fn run(&mut self, rng: &mut StdRng) -> Option<Vec<usize>> {
        loop {
            let Some(position) = self.lowest_entropy(rng) else {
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
    fn lowest_entropy(&self, rng: &mut StdRng) -> Option<usize> {
        let patterns = self.weights.len();
        (0..self.remaining.len())
            .filter(|&p| self.remaining[p] > 1)
            .map(|p| {
                let weights = (0..patterns)
                    .filter(|&t| self.allowed[p * patterns + t])
                    .map(|t| self.weights[t]);
                let (total, weighted_log) = weights.fold((0.0, 0.0), |(sum, log), w: f64| {
                    (sum + w, w.mul_add(w.ln(), log))
                });
                // ln(Σw) − Σ(w ln w)/Σw equals −Σ p ln p for p = w/Σw.
                (
                    total.ln() - weighted_log / total + rng.random_range(0.0..1e-6),
                    p,
                )
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, p)| p)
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
            self.allowed[slot] = false;
            self.remaining[position] -= 1;
            self.pending.push((position, pattern));
        }
    }

    /// Spreads the pending bans: a pattern next to a ban loses that support, and with no
    /// support left from some side it is banned too. Returns `false` when a position runs
    /// out of patterns.
    fn propagate(&mut self) -> bool {
        let patterns = self.weights.len();
        while let Some((position, pattern)) = self.pending.pop() {
            if self.remaining[position] == 0 {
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

        self.remaining.iter().all(|&r| r > 0)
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
