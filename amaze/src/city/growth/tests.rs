//! Tests of road growth.

use super::RoadGrowth;
use crate::city::{CityGrid, RoadClass};
use crate::collections::{HashSet, VecDeque};
use crate::grid_coord_2d::GridCoord2D;

/// Returns how many 4-connected groups the road tiles form.
fn road_components(city: &CityGrid) -> usize {
    let roads: HashSet<GridCoord2D> = city
        .iter()
        .filter(|(_, t)| t.road().is_some())
        .map(|(c, _)| c)
        .collect();
    let mut seen = HashSet::new();
    let mut components = 0;
    for &start in &roads {
        if !seen.insert(start) {
            continue;
        }

        components += 1;
        let mut queue = VecDeque::from([start]);
        while let Some(at) = queue.pop_front() {
            for slot in 0..4 {
                if let Some(next) = city.neighbour(at, slot).filter(|n| roads.contains(n)) {
                    if seen.insert(next) {
                        queue.push_back(next);
                    }
                }
            }
        }
    }

    components
}

#[test]
fn networks_are_connected_with_highways_and_streets() {
    for seed in 0..10 {
        let city = RoadGrowth::new(seed).generate(96, 64);
        let classes: HashSet<RoadClass> = city.iter().filter_map(|(_, t)| t.road()).collect();
        let roads = city.iter().filter(|(_, t)| t.road().is_some()).count();

        assert_eq!(road_components(&city), 1, "seed {seed}");
        assert!(
            classes.contains(&RoadClass::Highway) && classes.contains(&RoadClass::Street),
            "seed {seed}"
        );
        assert!(roads > 300, "seed {seed}: {roads}");
        assert!(
            city.iter()
                .all(|(c, t)| t.road().is_none() || (c.x > 0 && c.y > 0 && c.x < 95 && c.y < 63))
        );
    }
}

#[test]
fn fewer_segments_grow_less_road() {
    let roads = |segments| {
        RoadGrowth::new(3)
            .with_segments(segments)
            .generate(96, 64)
            .iter()
            .filter(|(_, t)| t.road().is_some())
            .count()
    };

    assert!(roads(40) < roads(400));
}

#[test]
fn tiny_maps_stay_empty() {
    assert!(
        RoadGrowth::new(1)
            .generate(4, 4)
            .iter()
            .all(|(_, t)| t.road().is_none())
    );
}

#[test]
fn same_seed_gives_same_network() {
    assert_eq!(
        RoadGrowth::new(8).generate(64, 48),
        RoadGrowth::new(8).generate(64, 48)
    );
    assert_ne!(
        RoadGrowth::new(8).generate(64, 48),
        RoadGrowth::new(9).generate(64, 48)
    );
}
