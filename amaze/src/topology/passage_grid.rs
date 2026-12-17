//! Open and closed passages between the cells of any [`Topology`].

use crate::prelude_alloc::*;
mod conversions;
#[cfg(test)]
mod tests;

use super::{CellId, MAX_SLOTS, Topology};
use crate::collections::VecDeque;

/// A maze on an arbitrary [`Topology`]: for every cell, which of its slots are open.
///
/// A new grid has every passage closed. Passages are always kept symmetric: opening the slot
/// from `a` to `b` also opens the slot from `b` to `a`.
///
/// # Examples
///
/// ```
/// use amaze::topology::{HexTopology, PassageGrid, Topology};
///
/// let mut grid = PassageGrid::new(HexTopology::new(2, 1));
/// grid.open_passage(0, 1);
///
/// assert!(grid.is_perfect());
/// assert_eq!(grid.open_neighbours(1).collect::<Vec<_>>(), vec![0]);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PassageGrid<T> {
    /// The grid the passages live on.
    topology: T,
    /// Open slots per cell, bit `s` set when slot `s` is open. One entry per cell.
    open: Vec<u32>,
}

impl<T: Topology> PassageGrid<T> {
    /// Creates a grid on `topology` with every passage closed.
    ///
    /// # Panics
    ///
    /// Panics when a cell of `topology` has more than [`MAX_SLOTS`] slots.
    #[must_use]
    pub fn new(topology: T) -> Self {
        assert!(
            topology
                .cells()
                .all(|cell| topology.slot_count(cell) <= MAX_SLOTS),
            "topology cells may have at most {MAX_SLOTS} slots"
        );
        let open = vec![0; topology.cell_count()];

        Self { topology, open }
    }

    /// Returns the topology the passages live on.
    #[must_use]
    pub const fn topology(&self) -> &T {
        &self.topology
    }

    /// Returns whether `slot` of `cell` is an open passage.
    ///
    /// # Panics
    ///
    /// Panics when `cell` is out of range.
    #[must_use]
    pub fn is_open(&self, cell: CellId, slot: usize) -> bool {
        slot < MAX_SLOTS && self.open[cell] & (1 << slot) != 0
    }

    /// Returns whether `slot` of `cell` leads to a neighbour and the topology permits
    /// opening it now (see [`Topology::permits`]); for example, it must not cross an open
    /// passage.
    ///
    /// # Panics
    ///
    /// Panics when `cell` is out of range.
    #[must_use]
    pub fn can_open(&self, cell: CellId, slot: usize) -> bool {
        if self.topology.neighbour(cell, slot).is_none() {
            return false;
        }

        self.topology.permits(cell, slot, &|other, other_slot| {
            self.is_open(other, other_slot)
        })
    }

    /// Returns whether the open passage through `slot` of `cell` may close now (see
    /// [`Topology::permits_closing`]); `false` when it is not open.
    #[must_use]
    pub fn can_close(&self, cell: CellId, slot: usize) -> bool {
        if !self.is_open(cell, slot) {
            return false;
        }

        self.topology
            .permits_closing(cell, slot, &|other, other_slot| {
                self.is_open(other, other_slot)
            })
    }

    /// Returns whether the adjacent cells `a` and `b` can be joined now (see
    /// [`Self::can_open`]). Returns `false` when they are not adjacent.
    #[must_use]
    pub fn can_open_between(&self, a: CellId, b: CellId) -> bool {
        self.topology
            .slot_towards(a, b)
            .is_some_and(|slot| self.can_open(a, slot))
    }

    /// Opens the passage between the adjacent cells `a` and `b`.
    ///
    /// # Panics
    ///
    /// Panics when `a` and `b` are not adjacent.
    pub fn open_passage(&mut self, a: CellId, b: CellId) {
        let slot = self.slot_between(a, b);
        self.set_slot(a, slot, true);
    }

    /// Closes the passage between the adjacent cells `a` and `b`.
    ///
    /// # Panics
    ///
    /// Panics when `a` and `b` are not adjacent.
    pub fn close_passage(&mut self, a: CellId, b: CellId) {
        let slot = self.slot_between(a, b);
        self.set_slot(a, slot, false);
    }

    /// Opens or closes `slot` of `cell` and the matching slot of its neighbour.
    ///
    /// Boundary slots have no neighbour and are left unchanged.
    ///
    /// # Panics
    ///
    /// Panics when `cell` is out of range.
    pub fn set_slot(&mut self, cell: CellId, slot: usize, open: bool) {
        let Some(other) = self.topology.neighbour(cell, slot) else {
            return;
        };
        let back = self
            .topology
            .opposite_slot(cell, slot)
            .expect("topology neighbourhood is symmetric");

        Self::set_bit(&mut self.open[cell], slot, open);
        Self::set_bit(&mut self.open[other], back, open);
    }

    /// Iterates over the neighbours of `cell` reachable through open passages, in slot order.
    pub fn open_neighbours(&self, cell: CellId) -> impl Iterator<Item = CellId> + '_ {
        (0..self.topology.slot_count(cell))
            .filter(move |&slot| self.is_open(cell, slot))
            .filter_map(move |slot| self.topology.neighbour(cell, slot))
    }

    /// Returns the number of open passages of `cell`.
    ///
    /// Counts only slots that lead to a neighbour, so stray bits (for example from a
    /// hand-edited serialized grid) never count as passages.
    #[must_use]
    pub fn degree(&self, cell: CellId) -> usize {
        self.open_neighbours(cell).count()
    }

    /// Returns the number of open passages in the whole grid.
    ///
    /// Topologies where two slots of a cell join the same pair of cells count each slot pair
    /// as its own passage.
    #[must_use]
    pub fn passage_count(&self) -> usize {
        self.topology
            .cells()
            .map(|cell| self.degree(cell))
            .sum::<usize>()
            / 2
    }

    /// Returns the breadth-first distance from `start` to every cell through open passages,
    /// or `None` for unreachable cells.
    ///
    /// # Panics
    ///
    /// Panics when `start` is out of range.
    #[must_use]
    pub fn distances(&self, start: CellId) -> Vec<Option<usize>> {
        self.distances_from([start])
    }

    /// Returns every cell's breadth-first distance to the nearest of `sources` through open
    /// passages, or `None` for cells no source reaches: a Dijkstra map with unit steps.
    ///
    /// # Panics
    ///
    /// Panics when a source is out of range.
    ///
    /// # Examples
    ///
    /// ```
    /// use amaze::topology::{PassageGrid, SquareTopology};
    ///
    /// let mut grid = PassageGrid::new(SquareTopology::new(5, 1));
    /// (0..4).for_each(|cell| grid.open_passage(cell, cell + 1));
    ///
    /// let map = grid.distances_from([0, 4]);
    /// assert_eq!(map, [Some(0), Some(1), Some(2), Some(1), Some(0)]);
    /// ```
    #[must_use]
    pub fn distances_from(&self, sources: impl IntoIterator<Item = CellId>) -> Vec<Option<usize>> {
        let mut distances = vec![None; self.open.len()];
        let mut queue = VecDeque::new();
        for source in sources {
            distances[source] = Some(0);
            queue.push_back(source);
        }

        while let Some(cell) = queue.pop_front() {
            let next = distances[cell].map(|d| d + 1);
            for neighbour in self.open_neighbours(cell) {
                if distances[neighbour].is_none() {
                    distances[neighbour] = next;
                    queue.push_back(neighbour);
                }
            }
        }

        distances
    }

    /// Returns the two cells farthest apart in the component of `cell` and their distance,
    /// by two breadth-first sweeps: the cell farthest from `cell`, then the cell farthest
    /// from that one. Exact on perfect mazes, where this is the best entrance and exit
    /// pair; a lower bound when the passages have loops.
    ///
    /// # Panics
    ///
    /// Panics when `cell` is out of range.
    ///
    /// # Examples
    ///
    /// ```
    /// use amaze::topology::{PassageGrid, SquareTopology};
    ///
    /// let mut grid = PassageGrid::new(SquareTopology::new(3, 3));
    /// for (a, b) in [(0, 1), (1, 2), (2, 5), (5, 4), (4, 3), (3, 6), (6, 7), (7, 8)] {
    ///     grid.open_passage(a, b);
    /// }
    ///
    /// assert_eq!(grid.diameter(4), (0, 8, 8));
    /// ```
    #[must_use]
    pub fn diameter(&self, cell: CellId) -> (CellId, CellId, usize) {
        let farthest = |from: CellId| {
            let distances = self.distances(from);
            // The lowest cell wins ties, so the result is deterministic.
            (0..distances.len())
                .filter_map(|c| distances[c].map(|d| (d, core::cmp::Reverse(c))))
                .max()
                .map_or((from, 0), |(d, core::cmp::Reverse(c))| (c, d))
        };
        let (first, _) = farthest(cell);
        let (second, length) = farthest(first);

        (first.min(second), first.max(second), length)
    }

    /// Returns whether every cell is reachable from every other cell.
    ///
    /// An empty grid counts as connected.
    #[must_use]
    pub fn is_connected(&self) -> bool {
        self.open.is_empty() || self.distances(0).iter().all(Option::is_some)
    }

    /// Returns whether the passages form a spanning tree: connected and without loops.
    ///
    /// An empty grid counts as perfect: it is the (empty) spanning tree of an empty graph.
    #[must_use]
    pub fn is_perfect(&self) -> bool {
        let expected_passages = self.open.len().saturating_sub(1);

        self.passage_count() == expected_passages && self.is_connected()
    }

    /// Returns the slot of `a` leading to `b`.
    ///
    /// # Panics
    ///
    /// Panics when `a` and `b` are not adjacent.
    fn slot_between(&self, a: CellId, b: CellId) -> usize {
        self.topology
            .slot_towards(a, b)
            .unwrap_or_else(|| panic!("cells {a} and {b} are not adjacent"))
    }

    /// Sets or clears bit `slot` of `bits`.
    fn set_bit(bits: &mut u32, slot: usize, open: bool) {
        if open {
            *bits |= 1 << slot;
        } else {
            *bits &= !(1 << slot);
        }
    }
}
