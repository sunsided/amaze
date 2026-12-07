//! The floor tiles of a dungeon as a graph: breadth-first distances and articulation points.

use crate::dungeon::{DungeonGrid, TileType};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use std::collections::{HashMap, VecDeque};

/// The floors reachable from one tile, numbered row by row, with their edge neighbours.
#[derive(Debug, Clone)]
pub(super) struct FloorGraph {
    /// The floor tiles, row by row.
    pub tiles: Vec<GridCoord2D>,
    /// For each tile, the indices of its floor neighbours.
    pub neighbours: Vec<Vec<usize>>,
}

impl FloorGraph {
    /// Builds the graph of the floors that reach `anchor` through edge neighbours.
    pub fn around(dungeon: &DungeonGrid, anchor: GridCoord2D) -> Self {
        let mut tiles = dungeon.reachable_floors(anchor);
        tiles.sort_unstable_by_key(|c| (c.y, c.x));
        let index: HashMap<GridCoord2D, usize> =
            tiles.iter().enumerate().map(|(i, &c)| (c, i)).collect();
        let neighbours = tiles
            .iter()
            .map(|&c| {
                let around = [
                    (c.x.wrapping_sub(1), c.y),
                    (c.x + 1, c.y),
                    (c.x, c.y.wrapping_sub(1)),
                    (c.x, c.y + 1),
                ];
                around
                    .into_iter()
                    .filter(|&(x, y)| x < dungeon.width() && y < dungeon.height())
                    .map(|(x, y)| GridCoord2D::new(x, y))
                    .filter(|n| dungeon.get(*n) == Some(TileType::Floor))
                    .filter_map(|n| index.get(&n).copied())
                    .collect()
            })
            .collect();

        Self { tiles, neighbours }
    }

    /// Returns each tile's step count from the nearest of `sources` without entering
    /// `blocked` tiles (blocked sources are skipped), and each tile's predecessor on such a
    /// shortest walk.
    pub fn distances(
        &self,
        sources: &[usize],
        blocked: &[bool],
    ) -> (Vec<Option<usize>>, Vec<Option<usize>>) {
        let mut distance = vec![None; self.tiles.len()];
        let mut parent = vec![None; self.tiles.len()];
        let mut queue = VecDeque::new();
        for &source in sources.iter().filter(|&&source| !blocked[source]) {
            distance[source] = Some(0);
            queue.push_back(source);
        }

        while let Some(tile) = queue.pop_front() {
            let next_distance = distance[tile].map(|d| d + 1);
            for &next in &self.neighbours[tile] {
                if distance[next].is_none() && !blocked[next] {
                    distance[next] = next_distance;
                    parent[next] = Some(tile);
                    queue.push_back(next);
                }
            }
        }

        (distance, parent)
    }

    /// Returns which tiles are articulation points (chokepoints): removing one splits the
    /// floor apart. Iterative Tarjan, so large caves do not overflow the stack.
    pub fn articulation_points(&self) -> Vec<bool> {
        let n = self.tiles.len();
        let (mut order, mut low) = (vec![usize::MAX; n], vec![0; n]);
        let mut cut = vec![false; n];
        let mut time = 0;
        for root in 0..n {
            if order[root] != usize::MAX {
                continue;
            }

            order[root] = time;
            low[root] = time;
            time += 1;
            let mut root_children = 0;
            let mut stack = vec![(root, usize::MAX, 0)];
            while let Some(&mut (tile, parent, ref mut next)) = stack.last_mut() {
                if let Some(&child) = self.neighbours[tile].get(*next) {
                    *next += 1;
                    if order[child] == usize::MAX {
                        order[child] = time;
                        low[child] = time;
                        time += 1;
                        stack.push((child, tile, 0));
                    } else if child != parent {
                        low[tile] = low[tile].min(order[child]);
                    }
                    continue;
                }

                stack.pop();
                if parent == usize::MAX {
                    continue;
                }

                low[parent] = low[parent].min(low[tile]);
                if parent == root {
                    root_children += 1;
                } else if low[tile] >= order[parent] {
                    cut[parent] = true;
                }
            }

            cut[root] = root_children > 1;
        }

        cut
    }
}
