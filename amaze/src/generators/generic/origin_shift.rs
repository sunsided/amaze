//! Origin Shift: a perfect maze that keeps changing and stays perfect.

use super::{CellStep, CellVisitor, MazeGenerator, rng_from};
use crate::collections::VecDeque;
use crate::prelude_alloc::*;
use crate::topology::{CellId, PassageGrid, Topology};
use rand::RngExt;
use rand::rngs::StdRng;
use rand::seq::IndexedRandom;

/// Default number of origin shifts per cell, enough to forget the initial tree.
const DEFAULT_SHIFTS_PER_CELL: usize = 10;

/// Origin Shift (`CaptainLuma`, 2024): keep the maze as a tree whose edges point towards a
/// root, the origin. Each shift moves the origin to a random neighbour: the old origin points
/// at the new one, and the new one drops its own outgoing passage. One passage opens and one
/// closes, and the maze is perfect after every shift; many shifts approach a uniform maze.
///
/// This generator starts from a breadth-first tree, runs `shifts_per_cell` shifts per cell
/// and reports the final tree as carve steps. To animate the shifting itself, use
/// [`LiveOriginShift`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OriginShift {
    /// Seed of the random number generator.
    seed: u64,
    /// Shifts per cell before the maze is returned.
    shifts_per_cell: usize,
}

impl OriginShift {
    /// Creates a generator that always produces the same maze for the same seed.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            shifts_per_cell: DEFAULT_SHIFTS_PER_CELL,
        }
    }

    #[cfg(feature = "std")]
    /// Creates a generator with a random seed.
    #[must_use]
    pub fn new_random() -> Self {
        Self::new(rand::random())
    }

    /// Sets how many origin shifts per cell run before the maze is returned.
    #[must_use]
    pub const fn with_shifts_per_cell(mut self, shifts_per_cell: usize) -> Self {
        self.shifts_per_cell = shifts_per_cell;
        self
    }

    /// Returns the seed.
    #[must_use]
    pub const fn seed(&self) -> u64 {
        self.seed
    }
}

#[cfg(feature = "std")]
impl Default for OriginShift {
    fn default() -> Self {
        Self::new_random()
    }
}

impl MazeGenerator for OriginShift {
    fn carve<T: Topology, V: CellVisitor>(&self, grid: &mut PassageGrid<T>, visitor: &mut V) {
        let mut rng = rng_from(self.seed);
        let mut tree = RootedTree::breadth_first(grid);
        for _ in 0..self.shifts_per_cell * grid.topology().cell_count() {
            tree.shift(grid, &mut rng);
        }

        for cell in grid.topology().cells() {
            visitor.on_step(CellStep::Visit { cell });
            if let Some((parent, _)) = tree.parent[cell] {
                visitor.on_step(CellStep::Carve {
                    from: parent,
                    to: cell,
                });
            }
        }
    }

    fn name(&self) -> &'static str {
        "origin-shift"
    }

    fn description(&self) -> &'static str {
        "Moves the root of a rooted tree around; perfect after every step"
    }
}

/// One origin shift: the passage that opened and the one that closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shift {
    /// The passage from the old origin to the new one, now open.
    pub opened: (CellId, CellId),
    /// The passage the new origin used to lead out through, now closed; `None` when it was
    /// the same passage as `opened`.
    pub closed: Option<(CellId, CellId)>,
}

/// A maze that keeps changing through origin shifts and is perfect after every one, for
/// live animation.
///
/// # Examples
///
/// ```
/// use amaze::generators::LiveOriginShift;
/// use amaze::topology::SquareTopology;
///
/// let mut maze = LiveOriginShift::new(SquareTopology::new(8, 8), 1);
/// for _ in 0..100 {
///     maze.shift();
///     assert!(maze.grid().is_perfect());
/// }
/// ```
#[derive(Debug)]
pub struct LiveOriginShift<T> {
    /// The current maze.
    grid: PassageGrid<T>,
    /// The rooted tree behind the maze.
    tree: RootedTree,
    /// Random number generator of the run.
    rng: StdRng,
}

impl<T: Topology> LiveOriginShift<T> {
    /// Starts from a breadth-first maze on `topology`; the same seed gives the same shifts.
    #[must_use]
    pub fn new(topology: T, seed: u64) -> Self {
        let mut grid = PassageGrid::new(topology);
        let tree = RootedTree::breadth_first(&mut grid);

        Self {
            grid,
            tree,
            rng: rng_from(seed),
        }
    }

    /// Returns the current maze.
    #[must_use]
    pub const fn grid(&self) -> &PassageGrid<T> {
        &self.grid
    }

    /// Returns the current origins, one per tree.
    #[must_use]
    pub fn origins(&self) -> &[CellId] {
        &self.tree.origins
    }

    /// Moves a random origin to a random neighbour and returns what changed, or `None` when
    /// the drawn move was not permitted (a crossing, for example) and nothing changed.
    pub fn shift(&mut self) -> Option<Shift> {
        self.tree.shift(&mut self.grid, &mut self.rng)
    }
}

/// A spanning forest stored as parent pointers towards one origin per tree.
#[derive(Debug, Clone, PartialEq, Eq)]
struct RootedTree {
    /// For each cell, the cell its tree edge leads to and the slot it leaves through; `None`
    /// for origins. The slot matters where two cells are linked twice (a torus two cells
    /// wide).
    parent: Vec<Option<(CellId, usize)>>,
    /// The root of each tree.
    origins: Vec<CellId>,
}

impl RootedTree {
    /// Opens a breadth-first spanning tree in the empty `grid`, starting a new tree at the
    /// lowest cell not yet reached, and returns it rooted at each tree's start.
    fn breadth_first<T: Topology>(grid: &mut PassageGrid<T>) -> Self {
        let cell_count = grid.topology().cell_count();
        let mut tree = Self {
            parent: vec![None; cell_count],
            origins: Vec::new(),
        };
        let mut reached = vec![false; cell_count];
        let mut queue = VecDeque::new();

        for root in 0..cell_count {
            if reached[root] {
                continue;
            }

            reached[root] = true;
            tree.origins.push(root);
            queue.push_back(root);
            while let Some(cell) = queue.pop_front() {
                for slot in 0..grid.topology().slot_count(cell) {
                    let Some(next) = grid.topology().neighbour(cell, slot) else {
                        continue;
                    };
                    if reached[next] || !grid.can_open(cell, slot) {
                        continue;
                    }

                    reached[next] = true;
                    grid.set_slot(cell, slot, true);
                    let back = grid
                        .topology()
                        .opposite_slot(cell, slot)
                        .expect("linked cells");
                    tree.parent[next] = Some((cell, back));
                    queue.push_back(next);
                }
            }
        }

        tree
    }

    /// Moves a random origin to a random neighbour, if the topology permits the new passage.
    fn shift<T: Topology>(&mut self, grid: &mut PassageGrid<T>, rng: &mut StdRng) -> Option<Shift> {
        if self.origins.is_empty() {
            return None;
        }

        let index = rng.random_range(0..self.origins.len());
        let origin = self.origins[index];
        let slots: Vec<(usize, CellId)> = grid.topology().neighbour_slots(origin).collect();
        let &(slot, next) = slots.choose(rng)?;

        // The new origin already leads to the old one: only the direction flips.
        if let Some((_, outgoing)) = self.parent[next].filter(|&(parent, _)| parent == origin) {
            let back = grid
                .topology()
                .opposite_slot(next, outgoing)
                .expect("linked cells");
            self.move_origin(index, (origin, back), next);
            return Some(Shift {
                opened: (origin, next),
                closed: None,
            });
        }

        let outgoing = self.parent[next];
        if let Some((_, out_slot)) = outgoing {
            if !grid.can_close(next, out_slot) {
                return None;
            }
            grid.set_slot(next, out_slot, false);
        }

        if !grid.can_open(origin, slot) {
            if let Some((_, out_slot)) = outgoing {
                grid.set_slot(next, out_slot, true);
            }
            return None;
        }

        grid.set_slot(origin, slot, true);
        self.move_origin(index, (origin, slot), next);

        Some(Shift {
            opened: (origin, next),
            closed: outgoing.map(|(parent, _)| (next, parent)),
        })
    }

    /// Makes `next` the origin of tree `index`; the old origin leaves through `link`
    /// (its own cell and slot).
    fn move_origin(&mut self, index: usize, (origin, slot): (CellId, usize), next: CellId) {
        self.parent[origin] = Some((next, slot));
        self.parent[next] = None;
        self.origins[index] = next;
    }
}
