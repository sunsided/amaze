//! Tests of RRT networks.

use super::RrtNetwork;
use crate::city::{CityTile, RoadClass};
use crate::collections::{HashSet, VecDeque};
use crate::grid_coord_2d::GridCoord2D;

/// Returns the size of the 4-connected group of tiles around `start` for which `open` holds.
fn reach(
    start: GridCoord2D,
    width: usize,
    height: usize,
    open: impl Fn(GridCoord2D) -> bool,
) -> usize {
    let mut seen = HashSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some(at) = queue.pop_front() {
        let steps = [(0, -1), (1, 0), (0, 1), (-1, 0)];
        for (dx, dy) in steps {
            let (Some(x), Some(y)) = (at.x.checked_add_signed(dx), at.y.checked_add_signed(dy))
            else {
                continue;
            };
            let next = GridCoord2D::new(x, y);
            if x < width && y < height && open(next) && seen.insert(next) {
                queue.push_back(next);
            }
        }
    }

    seen.len()
}

#[test]
fn caves_are_one_connected_tree() {
    for seed in 0..4 {
        let caves = RrtNetwork::new(seed).generate(60, 40);
        let root = caves.exit().expect("the root is marked");

        assert!(
            caves.floor_count() > 300,
            "seed {seed}: {}",
            caves.floor_count()
        );
        assert_eq!(
            reach(root, 60, 40, |c| caves.is_floor(c)),
            caves.floor_count(),
            "seed {seed}"
        );
    }
}

#[test]
fn roads_are_connected_and_ranked() {
    let city = RrtNetwork::new(5).generate_roads(80, 60);
    let roads: Vec<(GridCoord2D, RoadClass)> = city
        .iter()
        .filter_map(|(c, t)| t.road().map(|class| (c, class)))
        .collect();
    let classes: HashSet<RoadClass> = roads.iter().map(|&(_, class)| class).collect();

    assert_eq!(
        reach(roads.first().expect("the city has roads").0, 80, 60, |c| {
            city.get(c).and_then(CityTile::road).is_some()
        }),
        roads.len()
    );
    assert_eq!(classes.len(), 3);
}

#[test]
fn the_tree_avoids_blocked_tiles() {
    // A river down the middle column; the tree starts left of it.
    let blocked: Vec<bool> = (0..41 * 30).map(|i| i % 41 == 25).collect();
    let caves = RrtNetwork::new(2).with_blocked(blocked).generate(41, 30);

    assert!((0..30).all(|y| !caves.is_floor(GridCoord2D::new(25, y))));
    assert!((0..30).all(|y| (26..41).all(|x| !caves.is_floor(GridCoord2D::new(x, y)))));
}

#[test]
fn empty_and_blocked_maps_stay_empty() {
    assert_eq!(RrtNetwork::new(1).generate(0, 0).floor_count(), 0);
    let blocked = vec![true; 20 * 20];
    assert_eq!(
        RrtNetwork::new(1)
            .with_blocked(blocked)
            .generate(20, 20)
            .floor_count(),
        0
    );
}

#[test]
fn same_seed_gives_same_network() {
    assert_eq!(
        RrtNetwork::new(8).generate(50, 30),
        RrtNetwork::new(8).generate(50, 30)
    );
    assert_ne!(
        RrtNetwork::new(8).generate(50, 30),
        RrtNetwork::new(9).generate(50, 30)
    );
}

#[test]
fn roads_stay_connected_along_a_diagonal_shore() {
    // Water above a diagonal shoreline: diagonal steps along it often meet a wet corner.
    let blocked: Vec<bool> = (0..60 * 60).map(|i| i % 60 > i / 60 + 8).collect();
    for seed in 0..6 {
        let city = RrtNetwork::new(seed)
            .with_blocked(blocked.clone())
            .generate_roads(60, 60);
        let roads: Vec<GridCoord2D> = city
            .iter()
            .filter_map(|(c, t)| t.road().map(|_| c))
            .collect();
        let road = |c: GridCoord2D| city.get(c).and_then(CityTile::road).is_some();

        assert!(
            roads.iter().all(|c| !blocked[c.y * 60 + c.x]),
            "seed {seed}"
        );
        let first = *roads.first().expect("the shore city has roads");
        assert_eq!(reach(first, 60, 60, road), roads.len(), "seed {seed}");
    }
}

#[test]
fn mismatched_masks_are_ignored() {
    let free = RrtNetwork::new(3).generate(40, 30);
    let mismatched = RrtNetwork::new(3)
        .with_blocked(vec![true; 7])
        .generate(40, 30);

    assert_eq!(free, mismatched);
}
