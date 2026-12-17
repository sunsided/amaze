//! A disjoint-set forest for the merge steps of Kruskal-style generators.

use crate::prelude_alloc::*;

/// A disjoint-set forest over the elements `0..size`, with path compression and union by
/// rank.
///
/// Each element starts in its own set. [`UnionFind::union`] merges two sets, and
/// [`UnionFind::find`] returns the representative of the set of an element. Both run in
/// near-constant amortized time.
#[derive(Debug, Clone)]
pub struct UnionFind {
    /// Parent of each element; a root is its own parent.
    parent: Vec<usize>,
    /// Upper bound of the tree height below each root. Only valid for roots.
    rank: Vec<u8>,
}

impl UnionFind {
    /// Creates `size` single-element sets, one for each element `0..size`.
    pub fn new(size: usize) -> Self {
        Self {
            parent: (0..size).collect(),
            rank: vec![0; size],
        }
    }

    /// Returns the representative of the set that contains `x`.
    ///
    /// Compresses the path from `x` to its root, so later calls are faster.
    ///
    /// # Panics
    ///
    /// Panics if `x` is not smaller than the size given to [`UnionFind::new`].
    pub fn find(&mut self, x: usize) -> usize {
        if self.parent[x] != x {
            let root = self.find(self.parent[x]);
            self.parent[x] = root;
        }
        self.parent[x]
    }

    /// Merges the sets that contain `a` and `b`.
    ///
    /// Returns `true` if the two sets were different and are now merged, and `false` if
    /// `a` and `b` were already in the same set.
    ///
    /// # Panics
    ///
    /// Panics if `a` or `b` is not smaller than the size given to [`UnionFind::new`].
    pub fn union(&mut self, a: usize, b: usize) -> bool {
        let ra = self.find(a);
        let rb = self.find(b);

        if ra == rb {
            return false;
        }

        match self.rank[ra].cmp(&self.rank[rb]) {
            core::cmp::Ordering::Less => self.parent[ra] = rb,
            core::cmp::Ordering::Greater => self.parent[rb] = ra,
            core::cmp::Ordering::Equal => {
                self.parent[rb] = ra;
                self.rank[ra] += 1;
            }
        }

        true
    }
}
