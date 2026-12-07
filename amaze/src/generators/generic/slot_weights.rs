//! Relative weights for the direction a random walk or tree grows in.

#[cfg(test)]
mod tests;

use crate::topology::{CellId, Topology};

/// Relative weights for picking a passage by its direction: east–west, north–south, or
/// between the layers of a [`Layered`](crate::topology::Layered) topology.
///
/// The direction comes from the cell centres: a passage between cells with the same
/// centre changes layer, otherwise the larger of the horizontal and vertical offsets
/// decides. A weight of 0 means "only when nothing else is left", so the maze stays
/// perfect. When all three weights are equal, generators make the same choices as without
/// weights, so a seed gives the same maze.
///
/// With a layer weight of 0, [`Prim`](super::Prim) and [`Kruskal`](super::Kruskal) join
/// `n` layers with the minimum of `n - 1` stairs. The walkers
/// ([`RecursiveBacktracker`](super::RecursiveBacktracker), [`GrowingTree`](super::GrowingTree)
/// and [`HuntAndKill`](super::HuntAndKill)) still take a stair whenever a walk gets stuck
/// next to one: on three 8 × 8 floors about 10 to 16 instead of about 55.
///
/// Used by [`RecursiveBacktracker`](super::RecursiveBacktracker),
/// [`GrowingTree`](super::GrowingTree), [`HuntAndKill`](super::HuntAndKill),
/// [`Prim`](super::Prim) and [`Kruskal`](super::Kruskal). Wilson and Aldous-Broder sample
/// spanning trees uniformly, which weights would break, so they have none.
///
/// # Examples
///
/// ```
/// use amaze::generators::{MazeGenerator, RecursiveBacktracker, SlotWeights};
/// use amaze::topology::{Layered, SquareTopology};
///
/// // Three floors joined by as few stairs as the walk can manage.
/// let tower = Layered::new(SquareTopology::new(8, 8), 3);
/// let weights = SlotWeights { layer: 0, ..SlotWeights::UNIFORM };
/// let maze = RecursiveBacktracker::new(1).with_slot_weights(weights).generate(tower);
/// assert_eq!(maze.passage_count(), 8 * 8 * 3 - 1);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SlotWeights {
    /// Weight of passages that run mostly east–west.
    pub horizontal: u32,
    /// Weight of passages that run mostly north–south.
    pub vertical: u32,
    /// Weight of passages to another layer.
    pub layer: u32,
}

impl SlotWeights {
    /// Equal weights: every direction as likely as the plain algorithm makes it.
    pub const UNIFORM: Self = Self {
        horizontal: 1,
        vertical: 1,
        layer: 1,
    };

    /// Returns whether all three weights are equal.
    #[must_use]
    pub const fn is_uniform(&self) -> bool {
        self.horizontal == self.vertical && self.vertical == self.layer
    }

    /// Returns the weight of the passage from `from` to `to`.
    #[must_use]
    pub fn weight<T: Topology>(&self, topology: &T, from: CellId, to: CellId) -> u32 {
        let (a, b) = (topology.cell_centre(from), topology.cell_centre(to));
        let (dx, dy) = ((b.x - a.x).abs(), (b.y - a.y).abs());

        if dx < 1e-4 && dy < 1e-4 {
            self.layer
        } else if dx >= dy {
            self.horizontal
        } else {
            self.vertical
        }
    }
}

impl Default for SlotWeights {
    fn default() -> Self {
        Self::UNIFORM
    }
}
