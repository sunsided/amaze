//! Tests of light cycles.

use super::LightCycles;
use crate::city::CityGrid;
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

/// Returns whether any 2 × 2 square is road throughout, which trails beside each other
/// would make.
fn has_road_square(city: &CityGrid) -> bool {
    let road = |x, y| {
        city.get(GridCoord2D::new(x, y))
            .and_then(crate::city::CityTile::road)
            .is_some()
    };

    city.iter().any(|(c, _)| {
        road(c.x, c.y) && road(c.x + 1, c.y) && road(c.x, c.y + 1) && road(c.x + 1, c.y + 1)
    })
}

#[test]
fn trails_form_one_thin_network() {
    for seed in 0..12 {
        let city = LightCycles::new(seed).generate(64, 48);
        let roads = city.iter().filter(|(_, t)| t.road().is_some()).count();

        assert_eq!(road_components(&city), 1, "seed {seed}");
        assert!(!has_road_square(&city), "seed {seed}");
        assert!(roads > 150, "seed {seed}: {roads}");
    }
}

#[test]
fn one_rider_without_turns_rides_a_straight_line() {
    let city = LightCycles::new(3)
        .with_cycles(1)
        .with_chances(0.0, 0.0)
        .generate(64, 48);
    let roads: Vec<GridCoord2D> = city
        .iter()
        .filter(|(_, t)| t.road().is_some())
        .map(|(c, _)| c)
        .collect();

    assert!(roads.len() > 20);
    assert!(roads.iter().all(|c| c.x == roads[0].x) || roads.iter().all(|c| c.y == roads[0].y));
}

#[test]
fn edge_tiles_stay_free() {
    let city = LightCycles::new(5).generate(40, 30);

    assert!(
        city.iter()
            .all(|(c, t)| t.road().is_none() || (c.x > 0 && c.y > 0 && c.x < 39 && c.y < 29))
    );
}

#[test]
fn tiny_maps_and_no_riders_stay_empty() {
    assert!(
        LightCycles::new(1)
            .generate(2, 2)
            .iter()
            .all(|(_, t)| t.road().is_none())
    );
    assert!(
        LightCycles::new(1)
            .with_cycles(0)
            .generate(20, 20)
            .iter()
            .all(|(_, t)| t.road().is_none())
    );
}

#[test]
fn same_seed_gives_same_trails() {
    assert_eq!(
        LightCycles::new(8).generate(64, 48),
        LightCycles::new(8).generate(64, 48)
    );
    assert_ne!(
        LightCycles::new(8).generate(64, 48),
        LightCycles::new(9).generate(64, 48)
    );
}
