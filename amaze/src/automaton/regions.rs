//! Joining the open regions of an automaton.

use super::CellularAutomaton;
use crate::collections::{BinaryHeap, VecDeque};
use crate::prelude_alloc::*;
use crate::topology::{CellId, Topology};
use core::cmp::Reverse;

/// Marks cells that belong to no open region (walls) in a label vector.
const WALL: usize = usize::MAX;

impl<T: Topology> CellularAutomaton<T> {
    /// Returns the number of open regions: groups of dead cells joined through shared
    /// sides. Cells that only touch at a corner, or through links without a side (portals,
    /// stairs), do not join.
    #[must_use]
    pub fn open_region_count(&self) -> usize {
        self.label(|cell| !self.alive[cell]).1
    }

    /// Carves walls until the open cells of each part of the topology (cells joined through
    /// shared sides) form one region, each time along the path that crosses the fewest walls
    /// from the part's largest region, grown by the regions joined so far, to another one.
    /// Records the carved cells in [`changed`](Self::changed).
    ///
    /// # Panics
    ///
    /// Does not panic in practice: a part with more than one region always has a largest
    /// one.
    pub fn connect_open_regions(&mut self) {
        self.changed.clear();
        let (parts, part_count) = self.label(|_| true);
        let (mut labels, count) = self.label(|cell| !self.alive[cell]);
        let mut members = vec![Vec::new(); count];
        for (cell, &label) in labels.iter().enumerate().filter(|&(_, &l)| l != WALL) {
            members[label].push(cell);
        }

        let mut regions_of_part = vec![Vec::new(); part_count];
        for (label, cells) in members.iter().enumerate() {
            regions_of_part[parts[cells[0]]].push(label);
        }

        for regions in regions_of_part.into_iter().filter(|r| r.len() > 1) {
            let main = *regions
                .iter()
                .max_by_key(|&&label| members[label].len())
                .expect("the part holds regions");
            let sources = core::mem::take(&mut members[main]);
            let mut search = CheapestPaths::new(labels.len(), sources);
            for _ in 1..regions.len() {
                let end = search.next_region(self, &labels, main);
                let mut joined = core::mem::take(&mut members[labels[end]]);
                let mut cell = end;
                while labels[cell] != main {
                    if self.alive[cell] {
                        self.alive[cell] = false;
                        self.changed.push(cell);
                        joined.push(cell);
                    }
                    cell = search.parent[cell];
                }

                for &cell in &joined {
                    labels[cell] = main;
                }
                search.add_sources(joined);
            }
        }
    }

    /// Fills every open region except the largest (the first of equal size), so one
    /// region is left. Records the filled cells in [`changed`](Self::changed).
    pub fn keep_largest_open_region(&mut self) {
        self.changed.clear();
        let (labels, count) = self.label(|cell| !self.alive[cell]);
        let mut sizes = vec![0_usize; count];
        labels
            .iter()
            .filter(|&&l| l != WALL)
            .for_each(|&l| sizes[l] += 1);
        let Some(largest) = (0..count).max_by_key(|&l| (sizes[l], core::cmp::Reverse(l))) else {
            return;
        };

        for (cell, &label) in labels.iter().enumerate() {
            if label != WALL && label != largest {
                self.alive[cell] = true;
                self.changed.push(cell);
            }
        }
    }

    /// Labels the groups of `included` cells joined through shared sides `0..count`, and
    /// every other cell [`WALL`]; returns the labels and count.
    fn label(&self, included: impl Fn(CellId) -> bool) -> (Vec<usize>, usize) {
        let mut labels = vec![WALL; self.alive.len()];
        let mut count = 0;
        let mut queue = VecDeque::new();
        for start in self.topology.cells() {
            if !included(start) || labels[start] != WALL {
                continue;
            }

            labels[start] = count;
            queue.push_back(start);
            while let Some(cell) = queue.pop_front() {
                for next in self.side_neighbours(cell) {
                    if included(next) && labels[next] == WALL {
                        labels[next] = count;
                        queue.push_back(next);
                    }
                }
            }

            count += 1;
        }

        (labels, count)
    }

    /// Iterates over the neighbours of `cell` that share a side with it.
    fn side_neighbours(&self, cell: CellId) -> impl Iterator<Item = CellId> + '_ {
        self.topology
            .neighbour_slots(cell)
            .filter(move |&(slot, _)| self.topology.side(cell, slot).is_some())
            .map(|(_, next)| next)
    }
}

/// A search for the cheapest paths out of a growing region, by walls crossed: open cells
/// cost nothing, walls one. Joined regions become sources, so the search goes on from where
/// it stopped instead of starting again for every join.
struct CheapestPaths {
    /// Fewest walls crossed to reach each cell so far.
    cost: Vec<usize>,
    /// The cell each cell was reached from; `usize::MAX` for sources and unreached cells.
    parent: Vec<CellId>,
    /// Cells to expand, cheapest (then lowest id) first; stale entries are skipped.
    heap: BinaryHeap<Reverse<(usize, CellId)>>,
}

impl CheapestPaths {
    /// Starts a search from the region of `sources` on a topology of `cells` cells.
    fn new(cells: usize, sources: Vec<CellId>) -> Self {
        let mut search = Self {
            cost: vec![usize::MAX; cells],
            parent: vec![usize::MAX; cells],
            heap: BinaryHeap::new(),
        };
        search.add_sources(sources);

        search
    }

    /// Makes `cells` part of the region the search starts from.
    fn add_sources(&mut self, cells: Vec<CellId>) {
        for cell in cells {
            self.cost[cell] = 0;
            self.parent[cell] = usize::MAX;
            self.heap.push(Reverse((0, cell)));
        }
    }

    /// Returns the first cell of a region other than `main` on a cheapest path out of it.
    ///
    /// # Panics
    ///
    /// Panics when no other region shares a part of the topology with `main`.
    fn next_region<T: Topology>(
        &mut self,
        automaton: &CellularAutomaton<T>,
        labels: &[usize],
        main: usize,
    ) -> CellId {
        while let Some(Reverse((cost, cell))) = self.heap.pop() {
            if cost > self.cost[cell] {
                continue;
            }

            if labels[cell] != main && labels[cell] != WALL {
                return cell;
            }

            for next in automaton.side_neighbours(cell) {
                let next_cost = cost + usize::from(automaton.alive[next]);
                if next_cost < self.cost[next] {
                    self.cost[next] = next_cost;
                    self.parent[next] = cell;
                    self.heap.push(Reverse((next_cost, next)));
                }
            }
        }

        unreachable!("the caller joins only regions that share a part with `main`")
    }
}
