//! Chokepoints: the cells and links whose removal splits a map apart.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use crate::dungeon::{DungeonGrid, TileType};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use crate::topology::{PassageGrid, Topology};

/// The articulation points and bridges of an undirected graph, found by an iterative
/// Tarjan search, so large maps do not overflow the stack. Articulation points are natural
/// places for doors, locks and ambushes; bridges are links every route across them uses;
/// decorations placed off both keep a map connected.
///
/// # Examples
///
/// ```
/// use amaze::chokepoints::Chokepoints;
///
/// // Two triangles joined by the link 2–3.
/// let adjacency = vec![vec![1, 2], vec![0, 2], vec![0, 1, 3], vec![2, 4, 5], vec![3, 5], vec![3, 4]];
/// let found = Chokepoints::of(&adjacency);
///
/// assert_eq!(found.cells(), vec![2, 3]);
/// assert_eq!(found.bridges, vec![(2, 3)]);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Chokepoints {
    /// Per node, whether removing it leaves its component in more than one piece.
    pub articulation: Vec<bool>,
    /// The links whose removal splits their component, each as `(lower, higher)` node,
    /// sorted.
    pub bridges: Vec<(usize, usize)>,
}

impl Chokepoints {
    /// Finds the chokepoints of the graph whose node `i` links to the nodes in
    /// `adjacency[i]`. Links must be listed from both ends; a link listed twice between the
    /// same nodes counts as two parallel links, so it is no bridge.
    ///
    /// # Panics
    ///
    /// Panics when a neighbour index is out of range.
    #[must_use]
    pub fn of(adjacency: &[Vec<usize>]) -> Self {
        let mut search = Search::new(adjacency.len());
        for root in 0..adjacency.len() {
            if search.order[root] == UNSEEN {
                search.component(adjacency, root);
            }
        }

        search.bridges.sort_unstable();
        Self {
            articulation: search.cut,
            bridges: search.bridges,
        }
    }

    /// Returns the articulation points in ascending order.
    #[must_use]
    pub fn cells(&self) -> Vec<usize> {
        (0..self.articulation.len())
            .filter(|&i| self.articulation[i])
            .collect()
    }
}

impl<T: Topology> PassageGrid<T> {
    /// Returns the cells and open passages whose removal splits the maze. In a perfect maze
    /// every passage is a bridge and every cell that is not a dead end is an articulation
    /// point.
    #[must_use]
    pub fn chokepoints(&self) -> Chokepoints {
        let adjacency: Vec<Vec<usize>> = self
            .topology()
            .cells()
            .map(|cell| self.open_neighbours(cell).collect())
            .collect();

        Chokepoints::of(&adjacency)
    }
}

impl DungeonGrid {
    /// Returns the floor tiles whose removal splits the floor apart, over edge neighbours,
    /// row by row.
    ///
    /// # Examples
    ///
    /// ```
    /// use amaze::dungeon::{DungeonGrid, TileType};
    /// use amaze::preamble::GridCoord2D;
    ///
    /// let mut dungeon = DungeonGrid::new(5, 1);
    /// (0..5).for_each(|x| dungeon.set(GridCoord2D::new(x, 0), TileType::Floor));
    ///
    /// assert_eq!(dungeon.floor_chokepoints().len(), 3);
    /// ```
    #[must_use]
    pub fn floor_chokepoints(&self) -> Vec<GridCoord2D> {
        let width = self.width();
        let is_floor = |c: GridCoord2D| self.get(c) == Some(TileType::Floor);
        let adjacency: Vec<Vec<usize>> = (0..width * self.height())
            .map(|index| {
                let tile = GridCoord2D::new(index % width, index / width);
                if !is_floor(tile) {
                    return Vec::new();
                }

                [
                    (tile.x.wrapping_sub(1), tile.y),
                    (tile.x + 1, tile.y),
                    (tile.x, tile.y.wrapping_sub(1)),
                    (tile.x, tile.y + 1),
                ]
                .into_iter()
                .map(|(x, y)| GridCoord2D::new(x, y))
                .filter(|&n| is_floor(n))
                .map(|n| n.y * width + n.x)
                .collect()
            })
            .collect();

        Chokepoints::of(&adjacency)
            .cells()
            .into_iter()
            .map(|i| GridCoord2D::new(i % width, i / width))
            .collect()
    }
}

/// Marks a node the search has not reached.
const UNSEEN: usize = usize::MAX;

/// The state of an iterative Tarjan search.
struct Search {
    /// Per node, its discovery time, or [`UNSEEN`].
    order: Vec<usize>,
    /// Per node, the earliest discovery time reachable through its subtree and one back
    /// link.
    low: Vec<usize>,
    /// Per node, whether it is an articulation point.
    cut: Vec<bool>,
    /// The bridges found so far.
    bridges: Vec<(usize, usize)>,
    /// The next discovery time.
    time: usize,
}

/// A node on the search stack: the node, its parent, the next neighbour to look at, and
/// whether the link to the parent has been passed over once.
type Frame = (usize, usize, usize, bool);

impl Search {
    /// Creates a search over `nodes` nodes.
    fn new(nodes: usize) -> Self {
        Self {
            order: vec![UNSEEN; nodes],
            low: vec![0; nodes],
            cut: vec![false; nodes],
            bridges: Vec::new(),
            time: 0,
        }
    }

    /// Marks `node` discovered now.
    fn discover(&mut self, node: usize) {
        self.order[node] = self.time;
        self.low[node] = self.time;
        self.time += 1;
    }

    /// Searches the component of `root`, depth first without recursion.
    fn component(&mut self, adjacency: &[Vec<usize>], root: usize) {
        self.discover(root);
        let mut root_children = 0;
        let mut stack: Vec<Frame> = vec![(root, UNSEEN, 0, false)];
        while let Some(&mut (node, parent, ref mut next, ref mut skipped)) = stack.last_mut() {
            if let Some(&child) = adjacency[node].get(*next) {
                *next += 1;
                if self.order[child] == UNSEEN {
                    self.discover(child);
                    stack.push((child, node, 0, false));
                } else if child == parent && !*skipped {
                    // The link we came by; a second, parallel link is a real back link.
                    *skipped = true;
                } else {
                    self.low[node] = self.low[node].min(self.order[child]);
                }

                continue;
            }

            stack.pop();
            if parent == UNSEEN {
                continue;
            }

            self.low[parent] = self.low[parent].min(self.low[node]);
            if self.low[node] > self.order[parent] {
                self.bridges.push((parent.min(node), parent.max(node)));
            }

            if parent == root {
                root_children += 1;
            } else if self.low[node] >= self.order[parent] {
                self.cut[parent] = true;
            }
        }

        self.cut[root] = root_children > 1;
    }
}
