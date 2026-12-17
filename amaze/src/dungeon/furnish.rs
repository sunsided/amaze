//! Furnishing: placing start, goal, locks, keys, rewards and enemies in a finished dungeon.

use crate::prelude_alloc::*;
mod graph;
#[cfg(test)]
mod tests;

use super::{DungeonGenerationStep, DungeonGenerationVisitor, DungeonGrid, TileType};
use crate::grid_coord_2d::GridCoord2D;
use graph::FloorGraph;
use rand::SeedableRng;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;

/// Something placed on a floor tile by [`Furnisher`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Entity {
    /// Where the player enters.
    Start,
    /// What the player must reach.
    Goal,
    /// A locked door on a chokepoint of the way to the goal; locks are numbered from the
    /// start outwards.
    Lock(usize),
    /// The key to the lock of the same number.
    Key(usize),
    /// A treasure in a dead end away from the way to the goal.
    Reward,
    /// A challenge somewhere along the way.
    Enemy,
}

/// An entity and the floor tile it stands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Placement {
    /// The floor tile.
    pub coord: GridCoord2D,
    /// What stands there.
    pub entity: Entity,
}

/// The second step of a two-step generator (Green, Khalifa et al., *Two-step Constructive
/// Approaches for Dungeon Generation*, 2019): given any finished layout, place content by
/// rules on distance maps and chokepoints.
///
/// - Start and goal are the two ends of a longest shortest walk (a double sweep of
///   breadth-first searches).
/// - Locks sit on chokepoints that separate start from goal (articulation points on the
///   shortest walk between them that no loop bypasses), spread evenly; each
///   key lies as far from the start as possible in the part reachable with the earlier
///   keys, off the main walk where it can, so the dungeon can always be completed.
/// - Rewards go to the dead ends farthest from the main walk.
/// - Enemies go to random tiles away from the start and from each other.
///
/// Only the floors connected to the exit (or to the first floor) are furnished.
///
/// # Examples
///
/// ```
/// use amaze::dungeon::{BspDungeon, Entity, Furnisher};
///
/// let dungeon = BspDungeon::new(3).generate(60, 40);
/// let placements = Furnisher::new(1).with_locks(2).furnish(&dungeon);
/// assert!(placements.iter().any(|p| p.entity == Entity::Goal));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Furnisher {
    /// Seed of the random number generator, used for enemies.
    seed: u64,
    /// Locks to place at most.
    locks: usize,
    /// Rewards to place at most.
    rewards: usize,
    /// Enemies to place at most.
    enemies: usize,
}

/// Enemies keep at least this many steps from the start.
const ENEMY_START_DISTANCE: usize = 6;

/// Enemies keep at least this Manhattan distance from each other.
const ENEMY_SPACING: usize = 4;

impl Furnisher {
    /// Creates a furnisher for one lock, three rewards and five enemies.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            locks: 1,
            rewards: 3,
            enemies: 5,
        }
    }

    /// Sets how many locks to place at most; fewer when the way to the goal has fewer
    /// chokepoints.
    #[must_use]
    pub const fn with_locks(mut self, locks: usize) -> Self {
        self.locks = locks;
        self
    }

    /// Sets how many rewards to place at most; fewer when there are fewer dead ends.
    #[must_use]
    pub const fn with_rewards(mut self, rewards: usize) -> Self {
        self.rewards = rewards;
        self
    }

    /// Sets how many enemies to place at most.
    #[must_use]
    pub const fn with_enemies(mut self, enemies: usize) -> Self {
        self.enemies = enemies;
        self
    }

    /// Returns the placements for `dungeon`: start and goal first, then locks with their
    /// keys, rewards and enemies; empty for a dungeon without floor. Never two on one tile.
    #[must_use]
    pub fn furnish(&self, dungeon: &DungeonGrid) -> Vec<Placement> {
        self.furnish_with(dungeon, &mut ())
    }

    /// Furnishes `dungeon` and reports each placement as a
    /// [`DungeonGenerationStep::PlaceEntity`].
    pub fn furnish_with<V: DungeonGenerationVisitor>(
        &self,
        dungeon: &DungeonGrid,
        visitor: &mut V,
    ) -> Vec<Placement> {
        let anchor = dungeon
            .exit()
            .filter(|&exit| dungeon.get(exit) == Some(TileType::Floor));
        let Some(anchor) = anchor.or_else(|| dungeon.floor_iter().min_by_key(|c| (c.y, c.x)))
        else {
            return Vec::new();
        };

        let graph = FloorGraph::around(dungeon, anchor);
        if graph.tiles.is_empty() {
            return Vec::new();
        }

        let mut plan = Plan::new(&graph);
        plan.place_locks(self.locks);
        plan.place_rewards(self.rewards);
        plan.place_enemies(self.enemies, &mut StdRng::seed_from_u64(self.seed));

        let placements: Vec<Placement> = plan
            .placed
            .into_iter()
            .map(|(tile, entity)| Placement {
                coord: graph.tiles[tile],
                entity,
            })
            .collect();
        for &Placement { coord, entity } in &placements {
            visitor.on_step(&DungeonGenerationStep::PlaceEntity { coord, entity });
        }

        placements
    }
}

/// Furnishing in progress over a [`FloorGraph`].
struct Plan<'a> {
    /// The floors.
    graph: &'a FloorGraph,
    /// The start tile.
    start: usize,
    /// Step counts from the start.
    from_start: Vec<Option<usize>>,
    /// The shortest walk from start to goal, start first.
    path: Vec<usize>,
    /// The placements so far, as tile indices.
    placed: Vec<(usize, Entity)>,
    /// For each tile, whether something stands on it.
    used: Vec<bool>,
}

impl<'a> Plan<'a> {
    /// Places start and goal at the ends of a longest shortest walk.
    fn new(graph: &'a FloorGraph) -> Self {
        let open = vec![false; graph.tiles.len()];
        let start = farthest(&graph.distances(&[0], &open).0);
        let (from_start, parent) = graph.distances(&[start], &open);
        let goal = farthest(&from_start);
        let mut path = vec![goal];
        while let Some(previous) = parent[path[path.len() - 1]] {
            path.push(previous);
        }
        path.reverse();

        let mut used = vec![false; graph.tiles.len()];
        used[start] = true;
        used[goal] = true;
        let placed = if start == goal {
            vec![(start, Entity::Start)]
        } else {
            vec![(start, Entity::Start), (goal, Entity::Goal)]
        };

        Self {
            graph,
            start,
            from_start,
            path,
            placed,
            used,
        }
    }

    /// Picks up to `count` chokepoints spread along the main walk as locks and gives each a
    /// key reachable with the earlier keys.
    fn place_locks(&mut self, count: usize) {
        let cut = self.graph.articulation_points();
        let inner = &self.path[1..self.path.len().saturating_sub(1)];
        let goal = self.path[self.path.len() - 1];
        let chokepoints: Vec<usize> = inner
            .iter()
            .copied()
            .filter(|&t| cut[t] && !self.reaches_without(goal, t))
            .collect();
        let mut locks: Vec<usize> = (1..=count.min(chokepoints.len()))
            .map(|k| chokepoints[k * chokepoints.len() / (count.min(chokepoints.len()) + 1)])
            .collect();
        locks.dedup();

        let on_path = self.mask(&self.path);
        for (number, &lock) in locks.iter().enumerate() {
            let blocked = self.mask(&locks[number..]);
            let (reach, _) = self.graph.distances(&[self.start], &blocked);
            let candidates = (0..reach.len()).filter(|&t| reach[t].is_some() && !self.used[t]);
            let off_path = candidates
                .clone()
                .filter(|&t| !on_path[t])
                .max_by_key(|&t| reach[t]);
            let Some(key) = off_path.or_else(|| candidates.max_by_key(|&t| reach[t])) else {
                return;
            };

            self.place(lock, Entity::Lock(number));
            self.place(key, Entity::Key(number));
        }
    }

    /// Puts up to `count` rewards in the free dead ends farthest from the main walk.
    fn place_rewards(&mut self, count: usize) {
        let open = vec![false; self.graph.tiles.len()];
        let from_path = self.graph.distances(&self.path, &open).0;
        let mut dead_ends: Vec<usize> = (0..self.graph.tiles.len())
            .filter(|&t| self.graph.neighbours[t].len() == 1 && !self.used[t])
            .collect();
        dead_ends.sort_by_key(|&t| core::cmp::Reverse(from_path[t]));
        for tile in dead_ends.into_iter().take(count) {
            self.place(tile, Entity::Reward);
        }
    }

    /// Puts up to `count` enemies on random free tiles away from the start and each other.
    fn place_enemies(&mut self, count: usize, rng: &mut StdRng) {
        let mut tiles: Vec<usize> = (0..self.graph.tiles.len())
            .filter(|&t| {
                !self.used[t] && self.from_start[t].is_some_and(|d| d >= ENEMY_START_DISTANCE)
            })
            .collect();
        tiles.shuffle(rng);

        let mut enemies: Vec<usize> = Vec::new();
        for tile in tiles {
            if enemies.len() == count {
                break;
            }

            let spaced = enemies.iter().all(|&other| {
                let (a, b) = (self.graph.tiles[tile], self.graph.tiles[other]);
                a.x.abs_diff(b.x) + a.y.abs_diff(b.y) >= ENEMY_SPACING
            });
            if spaced {
                enemies.push(tile);
                self.place(tile, Entity::Enemy);
            }
        }
    }

    /// Returns whether `target` is reachable from the start with `tile` blocked.
    fn reaches_without(&self, target: usize, tile: usize) -> bool {
        self.graph.distances(&[self.start], &self.mask(&[tile])).0[target].is_some()
    }

    /// Records `entity` on `tile`.
    fn place(&mut self, tile: usize, entity: Entity) {
        self.used[tile] = true;
        self.placed.push((tile, entity));
    }

    /// Returns a per-tile flag that is set for `tiles`.
    fn mask(&self, tiles: &[usize]) -> Vec<bool> {
        let mut mask = vec![false; self.graph.tiles.len()];
        for &t in tiles {
            mask[t] = true;
        }

        mask
    }
}

/// Returns the reached tile with the largest distance, the lowest index on ties.
fn farthest(distance: &[Option<usize>]) -> usize {
    (0..distance.len())
        .filter(|&t| distance[t].is_some())
        .max_by_key(|&t| (distance[t], core::cmp::Reverse(t)))
        .unwrap_or(0)
}
