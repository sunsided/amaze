//! Birth and survival rules in B/S notation.

use crate::prelude_alloc::*;
use core::fmt;
use core::str::FromStr;

/// A life-like rule: which live-neighbour counts give birth to a dead cell and which keep a
/// live cell alive. Counts above 31 never do.
///
/// Parses from and prints as B/S notation, such as `B3/S12345`. The named rules come from
/// the Moore neighbourhood ([`Square8Topology`](crate::topology::Square8Topology)); on
/// topologies with other neighbour counts the same rule grows different patterns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rule {
    /// Bit `n` is set when `n` live neighbours give birth.
    birth: u32,
    /// Bit `n` is set when `n` live neighbours keep a cell alive.
    survival: u32,
}

impl Rule {
    /// `B3/S12345`: grows maze-like corridors from a random start.
    pub const MAZE: Self = Self::from_counts(&[3], &[1, 2, 3, 4, 5]);

    /// `B3/S1234` ("Mazectric"): mazes with longer straight corridors.
    pub const MAZECTRIC: Self = Self::from_counts(&[3], &[1, 2, 3, 4]);

    /// `B678/S345678`: smooths noise into open caves.
    pub const CAVE: Self = Self::from_counts(&[6, 7, 8], &[3, 4, 5, 6, 7, 8]);

    /// `B5678/S45678`, the 4-5 rule of `RogueBasin`'s caves with walls alive: a wall stays
    /// with four or more wall neighbours, an open cell walls up with five or more.
    pub const FOUR_FIVE: Self = Self::from_counts(&[5, 6, 7, 8], &[4, 5, 6, 7, 8]);

    /// Creates a rule from birth and survival counts.
    ///
    /// # Panics
    ///
    /// Panics when a count is 32 or more.
    #[must_use]
    pub const fn from_counts(birth: &[u8], survival: &[u8]) -> Self {
        Self {
            birth: mask(birth),
            survival: mask(survival),
        }
    }

    /// Returns whether a cell with `neighbours` live neighbours is alive next generation.
    #[must_use]
    pub const fn next(self, alive: bool, neighbours: usize) -> bool {
        let bits = if alive { self.survival } else { self.birth };

        neighbours < 32 && bits & (1 << neighbours) != 0
    }
}

/// Returns a bit mask with bit `n` set for every count `n` in `counts`.
const fn mask(counts: &[u8]) -> u32 {
    let mut bits = 0;
    let mut index = 0;
    while index < counts.len() {
        assert!(counts[index] < 32, "neighbour counts must be below 32");
        bits |= 1 << counts[index];
        index += 1;
    }

    bits
}

/// Why a rule string could not be parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleError {
    /// The string is not two `/`-separated parts, one starting with `B`, one with `S`.
    Format,
    /// A part contains something other than the digits `0` to `9`.
    Digit(char),
}

impl fmt::Display for RuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Format => write!(f, "expected a rule like B3/S12345"),
            Self::Digit(c) => write!(f, "unexpected {c:?} in rule, expected digits 0 to 9"),
        }
    }
}

impl core::error::Error for RuleError {}

impl FromStr for Rule {
    type Err = RuleError;

    /// Parses `B3/S12345`, case-insensitively and in either order (`S12345/B3`).
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (first, second) = s.trim().split_once('/').ok_or(RuleError::Format)?;
        let (mut birth, mut survival) = (None, None);
        for part in [first, second] {
            let mut chars = part.chars();
            let target = match chars.next().map(|c| c.to_ascii_uppercase()) {
                Some('B') => &mut birth,
                Some('S') => &mut survival,
                _ => return Err(RuleError::Format),
            };
            *target = Some(digit_mask(chars.as_str())?);
        }

        match (birth, survival) {
            (Some(birth), Some(survival)) => Ok(Self { birth, survival }),
            _ => Err(RuleError::Format),
        }
    }
}

/// Returns the mask of the single-digit counts in `digits`.
fn digit_mask(digits: &str) -> Result<u32, RuleError> {
    digits.chars().try_fold(0, |bits, c| {
        let digit = c.to_digit(10).ok_or(RuleError::Digit(c))?;
        Ok(bits | 1 << digit)
    })
}

impl fmt::Display for Rule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let digits = |bits: u32| -> String {
            (0..32)
                .filter(|n| bits & (1 << n) != 0)
                .map(|n: u32| n.to_string())
                .collect()
        };

        write!(f, "B{}/S{}", digits(self.birth), digits(self.survival))
    }
}
