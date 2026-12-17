//! A rewrite-rule engine after `MarkovJunior`: programs of pattern rules rewrite a grid of
//! characters until no rule applies.
//!
//! ```mermaid
//! flowchart TD
//!     S[sequence] -->|runs each child to the end| C[children in order]
//!     M[markov] -->|each step, the first child that applies| C2[children]
//!     O[one] -->|a random match| G[grid]
//!     A[all] -->|every non-overlapping match| G
//!     P[prl] -->|every match, each with chance p| G
//! ```

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

pub mod examples;
mod parse;
mod rule;

use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{RngExt, SeedableRng};
use rule::Rule;

/// Why a program cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// The XML is malformed at this byte offset.
    Syntax(usize),
    /// An element is not one of `one`, `all`, `prl`, `sequence`, `markov` or `rule`.
    UnknownTag(String),
    /// A required attribute is missing or empty.
    MissingAttribute(&'static str),
    /// A number attribute does not parse.
    BadNumber(&'static str),
    /// A pattern uses a character that is not among the values.
    UnknownValue(char),
    /// A pattern's rows differ in length, or input and output differ in size.
    RuleShape,
}

impl core::fmt::Display for ParseError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Syntax(at) => write!(f, "malformed XML at byte {at}"),
            Self::UnknownTag(tag) => write!(f, "unknown element <{tag}>"),
            Self::MissingAttribute(name) => write!(f, "missing attribute {name}"),
            Self::BadNumber(name) => write!(f, "attribute {name} is not a number"),
            Self::UnknownValue(c) => write!(f, "{c:?} is not among the values"),
            Self::RuleShape => write!(f, "a rule's patterns differ in shape"),
        }
    }
}

impl core::error::Error for ParseError {}

/// How a node runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NodeKind {
    /// Each step rewrites one random match.
    One,
    /// Each step rewrites a random maximal set of non-overlapping matches.
    All,
    /// Each step rewrites every match, each with the node's chance.
    Parallel,
    /// Runs its children one after the other, each until it stops.
    Sequence,
    /// Each step runs one step of the first child that can make one.
    Markov,
}

/// A node of a program.
#[derive(Debug, Clone, PartialEq)]
struct Node {
    /// How the node runs.
    kind: NodeKind,
    /// Most steps the node makes, if limited.
    steps: Option<usize>,
    /// Chance that a `prl` node rewrites a match.
    chance: f64,
    /// The rules of a rule node, every orientation listed.
    rules: Vec<Rule>,
    /// The children of a `sequence` or `markov` node.
    children: Vec<Node>,
}

/// A node's progress during a run.
#[derive(Debug, Clone, Default)]
struct State {
    /// Steps made so far.
    count: usize,
    /// The running child of a sequence.
    current: usize,
    /// The children's progress.
    children: Vec<State>,
}

impl State {
    /// Creates the fresh progress of `node`.
    fn of(node: &Node) -> Self {
        Self {
            count: 0,
            current: 0,
            children: node.children.iter().map(Self::of).collect(),
        }
    }
}

/// A rewrite program after `MarkovJunior` (Gumin), read from a subset of its XML: `one`,
/// `all` and `prl` rule nodes (rules as `in`/`out` attributes or `<rule>` children, rows
/// split by `/`, `*` as wildcard), inside `sequence` and `markov` nodes. The root names the
/// `values`; the grid starts filled with the first, and with `origin="True"` the centre
/// holds the second. Rules apply in every rotation and reflection unless
/// `symmetry="()"`; `steps` limits the steps of a rule node (as in `MarkovJunior`, it has no
/// effect on `sequence` and `markov`) and `p` is the chance of a `prl` rewrite. Several
/// `<rule>` children of one rule node form one rule set: each step picks among the
/// matches of all of them.
///
/// # Examples
///
/// ```
/// use amaze::rewrite::{Program, examples};
///
/// let program = Program::parse(examples::MAZE_BACKTRACKER)?;
/// let rows = program.run(21, 21, 4);
/// assert_eq!(rows.len(), 21);
/// assert!(rows.iter().all(|row| !row.contains('G')));
/// # Ok::<(), amaze::rewrite::ParseError>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    /// The characters a grid cell may hold; the first fills a new grid.
    values: Vec<char>,
    /// Whether the centre starts with the second value.
    origin: bool,
    /// The root node.
    root: Node,
}

impl Program {
    /// Reads a program from `MarkovJunior`-style XML.
    ///
    /// # Errors
    ///
    /// A [`ParseError`] for malformed XML, unknown elements, missing or bad attributes,
    /// characters outside the values, or rules whose patterns differ in shape.
    pub fn parse(text: &str) -> Result<Self, ParseError> {
        parse::program(text)
    }

    /// Runs the program on a `width` × `height` grid until no node applies, or after
    /// `16 × width × height` steps, and returns the rows.
    #[must_use]
    pub fn run(&self, width: usize, height: usize, seed: u64) -> Vec<String> {
        self.execute(width, height, seed, None)
    }

    /// Runs like [`Self::run`] and hands the rows to `visit` after every step.
    pub fn run_with(
        &self,
        width: usize,
        height: usize,
        seed: u64,
        mut visit: impl FnMut(&[String]),
    ) -> Vec<String> {
        self.execute(width, height, seed, Some(&mut visit))
    }

    /// Runs the program, handing the rows to `visit`, if any, after every step.
    fn execute(
        &self,
        width: usize,
        height: usize,
        seed: u64,
        mut visit: Option<&mut Visitor<'_>>,
    ) -> Vec<String> {
        let mut grid = vec![0_u8; width * height];
        if self.origin && self.values.len() > 1 && !grid.is_empty() {
            grid[(height / 2) * width + width / 2] = 1;
        }

        let mut rng = StdRng::seed_from_u64(seed);
        let mut state = State::of(&self.root);
        let mut machine = Machine {
            grid: &mut grid,
            width,
            height,
            rng: &mut rng,
        };
        for _ in 0..16 * width * height {
            if !machine.step(&self.root, &mut state) {
                break;
            }

            if let Some(visit) = visit.as_mut() {
                visit(&self.rows(machine.grid, width));
            }
        }

        self.rows(&grid, width)
    }

    /// Returns the grid as rows of characters.
    fn rows(&self, grid: &[u8], width: usize) -> Vec<String> {
        grid.chunks(width.max(1))
            .map(|row| row.iter().map(|&v| self.values[usize::from(v)]).collect())
            .collect()
    }
}

/// A callback that receives the grid's rows after a step.
type Visitor<'v> = dyn FnMut(&[String]) + 'v;

/// The grid and randomness a program runs on.
struct Machine<'g> {
    /// Value index of every cell, row by row.
    grid: &'g mut [u8],
    /// Grid width.
    width: usize,
    /// Grid height.
    height: usize,
    /// The random number generator.
    rng: &'g mut StdRng,
}

impl Machine<'_> {
    /// Makes one step of `node`; returns whether anything happened.
    fn step(&mut self, node: &Node, state: &mut State) -> bool {
        match node.kind {
            NodeKind::Sequence => {
                while let Some(child) = node.children.get(state.current) {
                    if self.step(child, &mut state.children[state.current]) {
                        return true;
                    }

                    state.current += 1;
                }

                false
            }
            NodeKind::Markov => node
                .children
                .iter()
                .zip(&mut state.children)
                .any(|(child, child_state)| self.step(child, child_state)),
            _ if node.steps.is_some_and(|steps| state.count >= steps) => false,
            kind => {
                let changed = self.rewrite(node, kind);
                state.count += usize::from(changed);
                changed
            }
        }
    }

    /// Rewrites matches of `node`'s rules the way `kind` says; returns whether any was.
    fn rewrite(&mut self, node: &Node, kind: NodeKind) -> bool {
        let mut matches = self.matches(&node.rules);
        match kind {
            NodeKind::One => {
                let Some(&(rule, x, y)) =
                    matches.get(self.rng.random_range(0..matches.len().max(1)))
                else {
                    return false;
                };

                node.rules[rule].apply(self.grid, self.width, x, y);
                true
            }
            NodeKind::All => {
                matches.shuffle(self.rng);
                let mut touched = vec![false; self.grid.len()];
                let mut any = false;
                for (rule, x, y) in matches {
                    let rule = &node.rules[rule];
                    if rule.cells(self.width, x, y).all(|cell| !touched[cell])
                        && rule.matches(self.grid, self.width, x, y)
                    {
                        rule.cells(self.width, x, y)
                            .for_each(|cell| touched[cell] = true);
                        rule.apply(self.grid, self.width, x, y);
                        any = true;
                    }
                }

                any
            }
            _ => {
                let chosen: Vec<_> = matches
                    .into_iter()
                    .filter(|_| self.rng.random_bool(node.chance))
                    .collect();
                for &(rule, x, y) in &chosen {
                    node.rules[rule].apply(self.grid, self.width, x, y);
                }

                !chosen.is_empty()
            }
        }
    }

    /// Returns every `(rule, x, y)` where a rule matches and would change the grid.
    fn matches(&self, rules: &[Rule]) -> Vec<(usize, usize, usize)> {
        let mut found = Vec::new();
        for (index, rule) in rules.iter().enumerate() {
            if rule.width > self.width || rule.height > self.height {
                continue;
            }

            for y in 0..=self.height - rule.height {
                for x in 0..=self.width - rule.width {
                    if rule.matches(self.grid, self.width, x, y) {
                        found.push((index, x, y));
                    }
                }
            }
        }

        found
    }
}
