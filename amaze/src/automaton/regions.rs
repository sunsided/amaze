//! Joining the open regions of an automaton.

use super::CellularAutomaton;
use crate::topology::{CellId, Topology};
use std::collections::VecDeque;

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
    /// from the part's largest region to another one. Records the carved cells in
    /// [`changed`](Self::changed).
    pub fn connect_open_regions(&mut self) {
        self.changed.clear();
        let (parts, part_count) = self.label(|_| true);
        loop {
            let (labels, count) = self.label(|cell| !self.alive[cell]);
            let Some(main) = largest_split_region(&labels, count, &parts, part_count) else {
                return;
            };

            for cell in self.cheapest_path_out(&labels, main) {
                self.alive[cell] = false;
                self.changed.push(cell);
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
        let Some(largest) = (0..count).max_by_key(|&l| (sizes[l], std::cmp::Reverse(l))) else {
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

    /// Returns the walls on the path from region `main` to the nearest other region that
    /// crosses the fewest walls (a 0-1 breadth-first search: open cells cost nothing).
    ///
    /// # Panics
    ///
    /// Panics when no other region shares a part of the topology with `main`.
    fn cheapest_path_out(&self, labels: &[usize], main: usize) -> Vec<CellId> {
        let mut cost = vec![usize::MAX; labels.len()];
        let mut parent = vec![usize::MAX; labels.len()];
        let mut deque = VecDeque::new();
        for cell in self.topology.cells().filter(|&c| labels[c] == main) {
            cost[cell] = 0;
            deque.push_back(cell);
        }

        while let Some(cell) = deque.pop_front() {
            if labels[cell] != main && labels[cell] != WALL {
                return self.walls_back_to_main(cell, &parent, labels, main);
            }

            for next in self.side_neighbours(cell) {
                let step = usize::from(self.alive[next]);
                if cost[cell] + step < cost[next] {
                    cost[next] = cost[cell] + step;
                    parent[next] = cell;
                    if step == 0 {
                        deque.push_front(next);
                    } else {
                        deque.push_back(next);
                    }
                }
            }
        }

        unreachable!("the caller picks a region whose part holds another region")
    }

    /// Follows `parent` from `end` back to region `main` and returns the walls on the way.
    fn walls_back_to_main(
        &self,
        end: CellId,
        parent: &[CellId],
        labels: &[usize],
        main: usize,
    ) -> Vec<CellId> {
        let mut walls = Vec::new();
        let mut cell = end;
        while labels[cell] != main {
            if self.alive[cell] {
                walls.push(cell);
            }
            cell = parent[cell];
        }

        walls
    }

    /// Iterates over the neighbours of `cell` that share a side with it.
    fn side_neighbours(&self, cell: CellId) -> impl Iterator<Item = CellId> + '_ {
        self.topology
            .neighbour_slots(cell)
            .filter(move |&(slot, _)| self.topology.side(cell, slot).is_some())
            .map(|(_, next)| next)
    }
}

/// Returns the largest open region of the first part of the topology that holds more than
/// one region, or `None` when every part holds at most one.
fn largest_split_region(
    labels: &[usize],
    count: usize,
    parts: &[usize],
    part_count: usize,
) -> Option<usize> {
    let mut sizes = vec![0_usize; count];
    let mut part_of = vec![WALL; count];
    for (cell, &label) in labels.iter().enumerate().filter(|&(_, &l)| l != WALL) {
        sizes[label] += 1;
        part_of[label] = parts[cell];
    }

    let mut regions_per_part = vec![0_usize; part_count];
    for &part in &part_of {
        regions_per_part[part] += 1;
    }

    let part = (0..part_count).find(|&part| regions_per_part[part] > 1)?;

    (0..count)
        .filter(|&label| part_of[label] == part)
        .max_by_key(|&label| sizes[label])
}
