//! The growing tree of a space colonization.

use crate::prelude_alloc::*;
/// A point in tile units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Point {
    /// Horizontal position.
    pub x: f64,
    /// Vertical position, growing downwards.
    pub y: f64,
}

impl Point {
    /// Creates a point.
    pub(super) const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Returns the distance to `other`.
    fn distance(self, other: Self) -> f64 {
        (self.x - other.x).hypot(self.y - other.y)
    }
}

/// A tree of points, grown one node per pulled node and step. Node 0 is the root; every
/// other node comes after its parent.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Tree {
    /// Positions of the nodes, in growth order.
    nodes: Vec<Point>,
    /// Parent of each node; `None` only for the root.
    parents: Vec<Option<usize>>,
}

impl Tree {
    /// Grows a tree from `root` towards `attractors` with the given influence and kill
    /// radii, one tile per step, until the attractors are gone or nothing grows.
    pub(super) fn grow(root: Point, mut attractors: Vec<Point>, influence: f64, kill: f64) -> Self {
        let mut tree = Self {
            nodes: vec![root],
            parents: vec![None],
        };
        tree.consume(&mut attractors, 0, kill);

        // Each step adds at least one node, and nodes never stack, so this bounds the work.
        let limit = attractors.len().saturating_mul(8).saturating_add(64);
        for _ in 0..limit {
            let first_new = tree.nodes.len();
            for (node, target) in tree.pulls(&attractors, influence) {
                tree.sprout(node, target);
            }

            if tree.nodes.len() == first_new {
                break;
            }

            tree.consume(&mut attractors, first_new, kill);
        }

        tree
    }

    /// Returns the number of nodes.
    pub(super) fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Returns the position of `node`.
    pub(super) fn at(&self, node: usize) -> Point {
        self.nodes[node]
    }

    /// Returns the parent of `node`, `None` for the root.
    pub(super) fn parent(&self, node: usize) -> Option<usize> {
        self.parents[node]
    }

    /// Returns, for each node, the number of leaves at or below it.
    pub(super) fn leaf_counts(&self) -> Vec<usize> {
        let mut has_child = vec![false; self.len()];
        self.parents
            .iter()
            .flatten()
            .for_each(|&p| has_child[p] = true);

        let mut leaves: Vec<usize> = has_child.iter().map(|&c| usize::from(!c)).collect();
        for node in (1..self.len()).rev() {
            if let Some(parent) = self.parents[node] {
                leaves[parent] += leaves[node];
            }
        }

        leaves
    }

    /// Returns, for each pulled node, the point one step along its mean pull. Without any
    /// attractor in reach, the node nearest to any attractor is pulled straight at it, so
    /// the tree crosses gaps instead of stalling.
    fn pulls(&self, attractors: &[Point], influence: f64) -> Vec<(usize, Point)> {
        let mut sums = vec![(0.0, 0.0, 0_u32); self.len()];
        let mut closest: Option<(f64, usize, Point)> = None;
        for &attractor in attractors {
            let (distance, node) = self.nearest(attractor);
            if distance <= influence {
                let pull = &mut sums[node];
                *pull = (
                    pull.0 + (attractor.x - self.nodes[node].x) / distance,
                    pull.1 + (attractor.y - self.nodes[node].y) / distance,
                    pull.2 + 1,
                );
            } else if closest.is_none_or(|(d, _, _)| distance < d) {
                closest = Some((distance, node, attractor));
            }
        }

        let mut pulls: Vec<(usize, Point)> = sums
            .iter()
            .enumerate()
            .filter(|(_, sum)| sum.2 > 0)
            .filter_map(|(node, &(x, y, _))| self.step(node, x, y).map(|to| (node, to)))
            .collect();

        if pulls.is_empty() {
            if let Some((_, node, attractor)) = closest {
                let from = self.nodes[node];
                pulls.extend(
                    self.step(node, attractor.x - from.x, attractor.y - from.y)
                        .map(|to| (node, to)),
                );
            }
        }

        pulls
    }

    /// Returns the point one tile from `node` in direction `(x, y)`, or `None` when the
    /// direction cancels out.
    fn step(&self, node: usize, x: f64, y: f64) -> Option<Point> {
        let length = x.hypot(y);
        let from = self.nodes[node];

        (length > 1e-9).then(|| Point::new(from.x + x / length, from.y + y / length))
    }

    /// Adds a node at `to` under `parent`, unless a node already sits within half a tile.
    fn sprout(&mut self, parent: usize, to: Point) {
        if self.nodes.iter().all(|&node| node.distance(to) >= 0.5) {
            self.nodes.push(to);
            self.parents.push(Some(parent));
        }
    }

    /// Removes the attractors within `kill` of any node from `first` on.
    fn consume(&self, attractors: &mut Vec<Point>, first: usize, kill: f64) {
        attractors.retain(|&a| {
            self.nodes[first..]
                .iter()
                .all(|&node| node.distance(a) > kill)
        });
    }

    /// Returns the distance to and index of the node nearest to `point`.
    fn nearest(&self, point: Point) -> (f64, usize) {
        self.nodes
            .iter()
            .enumerate()
            .map(|(index, &node)| (node.distance(point), index))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .expect("the tree always has its root")
    }
}
