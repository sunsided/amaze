//! The road network of a city as a graph of intersections and the runs between them.

use super::{CityGrid, RoadClass, RoadShape, SLOTS};
use crate::collections::HashMap;
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use crate::prelude_alloc::*;

/// A road run between two nodes of a [`RoadGraph`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoadEdge {
    /// Index of the node the run starts at.
    pub from: usize,
    /// Index of the node the run ends at; equals `from` for a loop.
    pub to: usize,
    /// The road tiles of the run, both nodes included, in walking order.
    pub tiles: Vec<GridCoord2D>,
    /// The narrowest road class along the run.
    pub class: RoadClass,
}

impl RoadEdge {
    /// Returns the length of the run in steps.
    #[must_use]
    pub fn length(&self) -> usize {
        self.tiles.len() - 1
    }
}

/// The road network of a [`CityGrid`]: every road tile that is no straight or corner piece
/// is a node, and every run of road between two nodes is an edge. A ring of road without
/// any junction gets one node on it, so no road is left out.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RoadGraph {
    /// The nodes' tiles, row by row.
    pub nodes: Vec<GridCoord2D>,
    /// The edges, each once.
    pub edges: Vec<RoadEdge>,
}

impl RoadGraph {
    /// Extracts the road graph of `city`.
    pub(super) fn of(city: &CityGrid) -> Self {
        let mut graph = Self::default();
        let mut index: HashMap<GridCoord2D, usize> = HashMap::new();
        let mut walked = vec![[false; SLOTS]; city.width() * city.height()];
        for (coord, _) in city.iter() {
            if city
                .road_shape(coord)
                .is_some_and(|shape| !matches!(shape, RoadShape::Straight | RoadShape::Corner))
            {
                index.insert(coord, graph.nodes.len());
                graph.nodes.push(coord);
            }
        }

        for node in 0..graph.nodes.len() {
            graph.walk_from(city, node, &mut index, &mut walked);
        }

        // Rings without junctions: make their first tile a node.
        for (coord, _) in city.iter() {
            let unwalked = city
                .road_mask(coord)
                .is_some_and(|_| !walked[coord.y * city.width() + coord.x].contains(&true));
            if unwalked && !index.contains_key(&coord) {
                index.insert(coord, graph.nodes.len());
                graph.nodes.push(coord);
                graph.walk_from(city, graph.nodes.len() - 1, &mut index, &mut walked);
            }
        }

        graph
    }

    /// Follows every not yet walked road leaving `node` to the next node and records it as
    /// an edge.
    fn walk_from(
        &mut self,
        city: &CityGrid,
        node: usize,
        index: &mut HashMap<GridCoord2D, usize>,
        walked: &mut [[bool; SLOTS]],
    ) {
        let start = self.nodes[node];
        let width = city.width();
        for slot in 0..SLOTS {
            let Some(next) = city
                .neighbour(start, slot)
                .filter(|&n| city.road_mask(n).is_some())
            else {
                continue;
            };

            if walked[start.y * width + start.x][slot] {
                continue;
            }

            walked[start.y * width + start.x][slot] = true;
            let (tiles, last_slot) = follow(city, start, next, slot);
            let end = *tiles.last().expect("a run has two ends");
            walked[end.y * width + end.x][(last_slot + 2) % 4] = true;
            for pair in tiles.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let out = slot_towards(a, b);
                walked[a.y * width + a.x][out] = true;
                walked[b.y * width + b.x][(out + 2) % 4] = true;
            }

            let class = tiles
                .iter()
                .filter_map(|&t| city.get(t)?.road())
                .max()
                .expect("runs are roads");
            self.edges.push(RoadEdge {
                from: node,
                to: index[&end],
                tiles,
                class,
            });
        }
    }
}

/// Walks from `start` through `next` along straight and corner pieces until a node (or
/// `start` again) and returns the tiles and the slot of the last step.
fn follow(
    city: &CityGrid,
    start: GridCoord2D,
    mut next: GridCoord2D,
    mut slot: usize,
) -> (Vec<GridCoord2D>, usize) {
    let mut tiles = vec![start, next];
    while next != start
        && city
            .road_shape(next)
            .is_some_and(|s| matches!(s, RoadShape::Straight | RoadShape::Corner))
    {
        let mask = city.road_mask(next).expect("next is a road");
        let back = (slot + 2) % 4;
        slot = (0..4)
            .find(|&s| s != back && mask & (1 << s) != 0)
            .expect("pieces have two ends");
        next = city
            .neighbour(next, slot)
            .expect("the mask points inside the map");
        tiles.push(next);
    }

    (tiles, slot)
}

/// Returns the slot (bit of the road mask) of the step from `a` to its neighbour `b`.
fn slot_towards(a: GridCoord2D, b: GridCoord2D) -> usize {
    match (b.x.cmp(&a.x), b.y.cmp(&a.y)) {
        (_, core::cmp::Ordering::Less) => 0,
        (core::cmp::Ordering::Greater, _) => 1,
        (_, core::cmp::Ordering::Greater) => 2,
        _ => 3,
    }
}
