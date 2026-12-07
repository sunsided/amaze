//! Top-down division shared by recursive and blobby division.
//!
//! A region of cells splits into two sides. Each side may fall apart into several connected
//! pieces; random passages ("gaps in the wall") join the pieces into a tree, and every piece
//! is divided again until it is a single cell or small enough to stay a room. Joining pieces
//! with a spanning tree, not just one gap, keeps the result perfect on every topology.

use super::{CellStep, CellVisitor};
use crate::generators::helpers::union_find::UnionFind;
use crate::topology::{CellId, PassageGrid, Point2, Topology};
use rand::RngExt;
use rand::rngs::StdRng;
use rand::seq::{IndexedRandom, SliceRandom};

/// Smallest difference between two cell centre coordinates that counts as distinct.
const COORDINATE_EPSILON: f32 = 1e-4;

/// How a region is split into two sides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Cut {
    /// A straight cut through the cell centres across the region's longer extent.
    Straight,
    /// Two random seeds that grow into the region until they meet.
    Blobby,
}

/// A layout axis for straight cuts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Axis {
    /// The horizontal axis; cutting along it draws a vertical wall.
    X,
    /// The vertical axis; cutting along it draws a horizontal wall.
    Y,
}

impl Axis {
    /// Returns the coordinate of `point` on this axis.
    const fn of(self, point: Point2) -> f32 {
        match self {
            Self::X => point.x,
            Self::Y => point.y,
        }
    }

    /// Returns the other axis.
    const fn other(self) -> Self {
        match self {
            Self::X => Self::Y,
            Self::Y => Self::X,
        }
    }
}

/// A region still to divide: its stamp and its cells.
type Region = (usize, Vec<CellId>);

/// Divides every connected component of `grid` with `cut`, leaving regions of at most
/// `room_size` cells open as rooms (`0` for a perfect maze).
pub(super) fn divide<T: Topology, V: CellVisitor>(
    grid: &mut PassageGrid<T>,
    cut: Cut,
    room_size: usize,
    rng: &mut StdRng,
    visitor: &mut V,
) {
    let topology = grid.topology();
    let centres = match cut {
        Cut::Straight => topology
            .cells()
            .map(|cell| topology.cell_centre(cell))
            .collect(),
        Cut::Blobby => Vec::new(),
    };
    let mut division = Division {
        stamps: vec![0; topology.cell_count()],
        next_stamp: 1,
        centres,
    };

    let all: Vec<CellId> = topology.cells().collect();
    let mut stack = division.pieces(topology, &all, 0);
    while let Some((stamp, cells)) = stack.pop() {
        if cells.len() <= 1 {
            continue;
        }

        if cells.len() <= room_size {
            division.open_room(grid, stamp, &cells, visitor);
            continue;
        }

        let pieces = division.split(grid.topology(), cut, stamp, &cells, rng);
        division.join(grid, &pieces, &cells, rng, visitor);
        stack.extend(pieces);
    }

    join_leftovers(grid, rng, visitor);
}

/// Joins whatever the division left apart, with random permitted passages that do not close
/// a loop.
///
/// A piece can hang together only through links that never open, such as a weave tunnel on
/// a grid one cell wide, so its inside stays split; this pass repairs that. It changes
/// nothing when the division already built a tree per component.
fn join_leftovers<T: Topology, V: CellVisitor>(
    grid: &mut PassageGrid<T>,
    rng: &mut StdRng,
    visitor: &mut V,
) {
    let topology = grid.topology();
    let mut joined = UnionFind::new(topology.cell_count());
    let mut closed = Vec::new();
    for cell in topology.cells() {
        for (slot, neighbour) in topology.neighbour_slots(cell) {
            if grid.is_open(cell, slot) {
                joined.union(cell, neighbour);
            } else if cell < neighbour {
                closed.push((cell, slot, neighbour));
            }
        }
    }

    closed.shuffle(rng);
    for (cell, slot, neighbour) in closed {
        if grid.can_open(cell, slot) && joined.union(cell, neighbour) {
            grid.set_slot(cell, slot, true);
            visitor.on_step(CellStep::Carve {
                from: cell,
                to: neighbour,
            });
        }
    }
}

/// Bookkeeping of a division run.
struct Division {
    /// For each cell, the stamp of the region or piece it currently belongs to.
    stamps: Vec<usize>,
    /// The next unused stamp.
    next_stamp: usize,
    /// Cell centres for straight cuts; empty for blobby cuts.
    centres: Vec<Point2>,
}

impl Division {
    /// Returns a fresh stamp.
    fn fresh_stamp(&mut self) -> usize {
        self.next_stamp += 1;
        self.next_stamp - 1
    }

    /// Splits the region `cells` (stamped `stamp`) in two and returns the connected pieces of
    /// both sides, each with its own stamp.
    fn split<T: Topology>(
        &mut self,
        topology: &T,
        cut: Cut,
        stamp: usize,
        cells: &[CellId],
        rng: &mut StdRng,
    ) -> Vec<Region> {
        let (a, b) = (self.fresh_stamp(), self.fresh_stamp());
        let straight = cut == Cut::Straight && self.cut_straight(cells, a, b, rng);
        if !straight {
            self.cut_blobby(topology, stamp, cells, a, b, rng);
        }

        let (side_a, side_b): (Vec<CellId>, Vec<CellId>) =
            cells.iter().partition(|&&cell| self.stamps[cell] == a);
        let mut pieces = self.pieces(topology, &side_a, a);
        pieces.extend(self.pieces(topology, &side_b, b));

        pieces
    }

    /// Stamps `cells` with `a` or `b` by a straight cut through their centres across the
    /// longer extent. Returns `false`, stamping nothing, when all centres coincide (for
    /// example in a stack of levels).
    fn cut_straight(&mut self, cells: &[CellId], a: usize, b: usize, rng: &mut StdRng) -> bool {
        let (width, height) = (self.extent(cells, Axis::X), self.extent(cells, Axis::Y));

        // Cut across the longer side, as recursive division does to avoid long thin rooms.
        let primary = if (width - height).abs() < COORDINATE_EPSILON {
            if rng.random_bool(0.5) {
                Axis::X
            } else {
                Axis::Y
            }
        } else if width > height {
            Axis::X
        } else {
            Axis::Y
        };

        for axis in [primary, primary.other()] {
            let mut values: Vec<f32> = cells
                .iter()
                .map(|&cell| axis.of(self.centres[cell]))
                .collect();
            values.sort_by(f32::total_cmp);
            values.dedup_by(|a, b| (*a - *b).abs() < COORDINATE_EPSILON);
            if values.len() < 2 {
                continue;
            }

            let index = rng.random_range(1..values.len());
            let threshold = f32::midpoint(values[index - 1], values[index]);
            for &cell in cells {
                self.stamps[cell] = if axis.of(self.centres[cell]) < threshold {
                    a
                } else {
                    b
                };
            }

            return true;
        }

        false
    }

    /// Returns how far the centres of `cells` spread along `axis`.
    fn extent(&self, cells: &[CellId], axis: Axis) -> f32 {
        let (low, high) = cells
            .iter()
            .map(|&cell| axis.of(self.centres[cell]))
            .fold((f32::MAX, f32::MIN), |(low, high), v| {
                (low.min(v), high.max(v))
            });

        high - low
    }

    /// Stamps `cells` with `a` or `b` by growing two random seeds through the region
    /// (stamped `stamp`), one random frontier cell at a time.
    fn cut_blobby<T: Topology>(
        &mut self,
        topology: &T,
        stamp: usize,
        cells: &[CellId],
        a: usize,
        b: usize,
        rng: &mut StdRng,
    ) {
        let first = rng.random_range(0..cells.len());
        let second = (first + rng.random_range(1..cells.len())) % cells.len();
        let mut frontier = vec![cells[first], cells[second]];
        self.stamps[cells[first]] = a;
        self.stamps[cells[second]] = b;

        let mut open = Vec::new();
        while !frontier.is_empty() {
            let index = rng.random_range(0..frontier.len());
            let cell = frontier[index];
            open.clear();
            open.extend(
                topology
                    .neighbours(cell)
                    .filter(|&n| self.stamps[n] == stamp),
            );

            let Some(&next) = open.choose(rng) else {
                frontier.swap_remove(index);
                continue;
            };
            self.stamps[next] = self.stamps[cell];
            frontier.push(next);
        }
    }

    /// Returns the connected pieces of `cells` (all stamped `side`), each restamped with a
    /// fresh stamp.
    fn pieces<T: Topology>(&mut self, topology: &T, cells: &[CellId], side: usize) -> Vec<Region> {
        let mut pieces = Vec::new();
        for &start in cells {
            if self.stamps[start] != side {
                continue;
            }

            let stamp = self.fresh_stamp();
            self.stamps[start] = stamp;
            let mut piece = vec![start];
            let mut next = 0;
            while let Some(&cell) = piece.get(next) {
                next += 1;
                for neighbour in topology.neighbours(cell) {
                    if self.stamps[neighbour] == side {
                        self.stamps[neighbour] = stamp;
                        piece.push(neighbour);
                    }
                }
            }

            pieces.push((stamp, piece));
        }

        pieces
    }

    /// Opens random passages between `pieces` of the region `cells` until they form a tree.
    fn join<T: Topology, V: CellVisitor>(
        &self,
        grid: &mut PassageGrid<T>,
        pieces: &[Region],
        cells: &[CellId],
        rng: &mut StdRng,
        visitor: &mut V,
    ) {
        let first = pieces.iter().map(|&(stamp, _)| stamp).min().unwrap_or(0);
        let index = |cell: CellId| {
            self.stamps[cell]
                .checked_sub(first)
                .filter(|&i| i < pieces.len())
        };

        let mut edges: Vec<(CellId, usize, CellId)> = cells
            .iter()
            .flat_map(|&cell| {
                grid.topology()
                    .neighbour_slots(cell)
                    .map(move |(slot, n)| (cell, slot, n))
            })
            .filter(|&(cell, _, n)| {
                cell < n && index(n).is_some() && self.stamps[n] != self.stamps[cell]
            })
            .collect();
        edges.shuffle(rng);

        let mut joined = UnionFind::new(pieces.len());
        for (cell, slot, neighbour) in edges {
            let (Some(from), Some(to)) = (index(cell), index(neighbour)) else {
                continue;
            };
            if grid.can_open(cell, slot) && joined.union(from, to) {
                grid.set_slot(cell, slot, true);
                visitor.on_step(CellStep::Carve {
                    from: cell,
                    to: neighbour,
                });
            }
        }
    }

    /// Opens every passage inside the region `cells` (stamped `stamp`) that the topology
    /// permits, leaving it as one room.
    fn open_room<T: Topology, V: CellVisitor>(
        &self,
        grid: &mut PassageGrid<T>,
        stamp: usize,
        cells: &[CellId],
        visitor: &mut V,
    ) {
        for &cell in cells {
            for slot in 0..grid.topology().slot_count(cell) {
                let Some(neighbour) = grid.topology().neighbour(cell, slot) else {
                    continue;
                };
                if cell < neighbour && self.stamps[neighbour] == stamp && grid.can_open(cell, slot)
                {
                    grid.set_slot(cell, slot, true);
                    visitor.on_step(CellStep::Carve {
                        from: cell,
                        to: neighbour,
                    });
                }
            }
        }
    }
}
