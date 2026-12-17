//! Zones of nearly equal size, cut from random spanning trees, after the redistricting
//! methods of Cannon, Duchin, Randall and Rule (*Spanning Trees and Redistricting*, 2022).

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use crate::generators::{MazeGenerator, Wilson};
use crate::topology::{CellId, PassageGrid, Topology, component_labels};
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

/// How many spanning trees are drawn before [`partition`] gives up.
const ATTEMPTS: usize = 500;

/// Splits the cells of a connected `topology` into `zones` connected zones of nearly equal
/// size, for biomes, difficulty bands or lock-and-key areas.
///
/// Draws a uniform spanning tree with Wilson's algorithm and cuts off one subtree after
/// another, each with between `(1 − tolerance)` and `(1 + tolerance)` times `n / zones`
/// cells, `n` the cell count, picking uniformly among the edges that give such a subtree.
/// The rest of a cut tree is still a tree, so cutting continues on it; when no edge gives
/// a balanced cut, or the last zone ends up out of bounds, another tree is drawn, up to
/// 500 times. Zones follow the tree, so they are connected but often ragged; a smaller
/// tolerance makes balanced cuts rarer.
///
/// Returns each cell's zone, `0..zones`, row by row like the topology's cell ids, or
/// `None` when `zones` is 0 or exceeds the cell count, the topology is not connected, or
/// no tree gave a balanced split.
///
/// # Panics
///
/// Panics when `tolerance` is NaN.
///
/// # Examples
///
/// ```
/// use amaze::topology::SquareTopology;
/// use amaze::zones::partition;
///
/// let zones = partition(&SquareTopology::new(20, 15), 4, 0.1, 7).expect("balanced cuts exist");
/// for zone in 0..4 {
///     let size = zones.iter().filter(|&&z| z == zone).count();
///     assert!((67..=83).contains(&size));
/// }
/// ```
#[must_use]
pub fn partition<T: Topology + Clone>(
    topology: &T,
    zones: usize,
    tolerance: f64,
    seed: u64,
) -> Option<Vec<usize>> {
    assert!(!tolerance.is_nan(), "the tolerance must be a number");
    let cells = topology.cell_count();
    let (_, components) = component_labels(topology);
    if zones == 0 || zones > cells || components != 1 {
        return None;
    }

    let bounds = Bounds::new(cells, zones, tolerance.max(0.0));
    if bounds.low * zones > cells || bounds.high * zones < cells {
        return None;
    }

    let mut rng = StdRng::seed_from_u64(seed);

    (0..ATTEMPTS).find_map(|_| {
        let tree = Wilson::new(rng.random()).generate(topology.clone());
        cut(&tree, zones, bounds, &mut rng)
    })
}

/// The allowed zone sizes, in cells, both included.
#[derive(Debug, Clone, Copy)]
struct Bounds {
    /// Fewest cells a zone may have.
    low: usize,
    /// Most cells a zone may have.
    high: usize,
}

impl Bounds {
    /// Returns the sizes within `tolerance` of `cells / zones`, with at least one cell.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss,
        reason = "cell counts are far below 2^52"
    )]
    fn new(cells: usize, zones: usize, tolerance: f64) -> Self {
        let ideal = cells as f64 / zones as f64;

        Self {
            low: ((ideal * (1.0 - tolerance)).ceil() as usize).max(1),
            high: (ideal * (1.0 + tolerance)).floor() as usize,
        }
    }

    /// Returns whether a zone of `size` cells is allowed.
    const fn allows(self, size: usize) -> bool {
        self.low <= size && size <= self.high
    }
}

/// Cuts `zones − 1` balanced subtrees off the spanning tree carved in `tree`, and returns
/// each cell's zone, or `None` when some cut or the last zone is out of `bounds`.
fn cut<T: Topology>(
    tree: &PassageGrid<T>,
    zones: usize,
    bounds: Bounds,
    rng: &mut StdRng,
) -> Option<Vec<usize>> {
    let cells = tree.topology().cell_count();
    let mut zone = vec![usize::MAX; cells];
    for label in 0..zones - 1 {
        let root = zone.iter().position(|&z| z == usize::MAX)?;
        let rooted = Rooted::new(tree, &zone, root);
        let candidates: Vec<CellId> = rooted
            .order
            .iter()
            .copied()
            .filter(|&cell| cell != root && bounds.allows(rooted.size[cell]))
            .collect();
        if candidates.is_empty() {
            return None;
        }

        let chosen = candidates[rng.random_range(0..candidates.len())];
        rooted.assign_subtree(chosen, label, &mut zone);
    }

    let last = zone.iter().filter(|&&z| z == usize::MAX).count();
    if !bounds.allows(last) {
        return None;
    }

    for z in &mut zone {
        if *z == usize::MAX {
            *z = zones - 1;
        }
    }

    Some(zone)
}

/// The unassigned part of a spanning tree, rooted, with every cell's subtree size.
struct Rooted {
    /// Cells in depth-first preorder from the root.
    order: Vec<CellId>,
    /// Parent of each reached cell; `usize::MAX` for the root and unreached cells.
    parent: Vec<CellId>,
    /// Cells in the subtree below and including each reached cell.
    size: Vec<usize>,
}

impl Rooted {
    /// Roots the tree's passages among cells still without a zone at `root`.
    fn new<T: Topology>(tree: &PassageGrid<T>, zone: &[usize], root: CellId) -> Self {
        let cells = zone.len();
        let mut parent = vec![usize::MAX; cells];
        let mut seen = vec![false; cells];
        let mut order = Vec::new();
        let mut stack = vec![root];
        seen[root] = true;
        while let Some(at) = stack.pop() {
            order.push(at);
            for next in tree.open_neighbours(at) {
                if !seen[next] && zone[next] == usize::MAX {
                    seen[next] = true;
                    parent[next] = at;
                    stack.push(next);
                }
            }
        }

        let mut size = vec![1; cells];
        for &cell in order.iter().rev() {
            if parent[cell] != usize::MAX {
                size[parent[cell]] += size[cell];
            }
        }

        Self {
            order,
            parent,
            size,
        }
    }

    /// Gives every cell of the subtree below and including `top` the zone `label`.
    fn assign_subtree(&self, top: CellId, label: usize, zone: &mut [usize]) {
        zone[top] = label;
        // Preorder lists a subtree's cells right after its top, so one pass suffices.
        let start = self
            .order
            .iter()
            .position(|&c| c == top)
            .unwrap_or(self.order.len());
        for &cell in &self.order[start + 1..] {
            if zone[self.parent[cell]] == label {
                zone[cell] = label;
            }
        }
    }
}
