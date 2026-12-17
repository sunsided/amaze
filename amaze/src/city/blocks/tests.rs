//! Tests of block-subdivision cities.

use super::BlockCity;
use crate::city::{CityGrid, CityTile, RoadClass};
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
fn roads_form_one_network_with_every_class() {
    for seed in 0..10 {
        for river in [false, true] {
            let city = BlockCity::new(seed).with_river(river).generate(96, 64);
            let classes: HashSet<RoadClass> = city.iter().filter_map(|(_, t)| t.road()).collect();

            assert_eq!(road_components(&city), 1, "seed {seed} river {river}");
            assert!(
                classes.contains(&RoadClass::Arterial) && classes.contains(&RoadClass::Street),
                "seed {seed}"
            );
        }
    }
}

#[test]
fn blocks_hold_buildings_on_separate_lots_with_sidewalks() {
    let city = BlockCity::new(3).generate(96, 64);
    let lots: HashSet<u32> = city
        .iter()
        .filter_map(|(_, t)| match t {
            CityTile::Building { lot, .. } => Some(lot),
            _ => None,
        })
        .collect();

    assert!(lots.len() > 15, "{} lots", lots.len());
    assert!(city.iter().any(|(_, t)| t == CityTile::Sidewalk));
    assert!(city.iter().all(|(_, t)| t != CityTile::Empty));
}

#[test]
fn open_space_shares_control_parks_and_plazas() {
    let count = |city: &CityGrid, tile| city.iter().filter(|&(_, t)| t == tile).count();
    let green = BlockCity::new(5).with_open_space(1.0, 0.0).generate(64, 48);
    let built = BlockCity::new(5).with_open_space(0.0, 0.0).generate(64, 48);

    assert!(count(&green, CityTile::Park) > 0);
    assert_eq!(
        count(&built, CityTile::Park) + count(&built, CityTile::Plaza),
        0
    );
}

#[test]
fn small_maps_become_one_block() {
    let city = BlockCity::new(1).generate(8, 8);

    assert!(city.iter().all(|(_, t)| t.road().is_none()));
}

#[test]
fn same_seed_gives_same_city() {
    assert_eq!(
        BlockCity::new(8).generate(64, 48),
        BlockCity::new(8).generate(64, 48)
    );
    assert_ne!(
        BlockCity::new(8).generate(64, 48),
        BlockCity::new(9).generate(64, 48)
    );
}

#[test]
fn plaza_share_makes_plazas() {
    let count = |city: &CityGrid, tile| city.iter().filter(|&(_, t)| t == tile).count();
    let paved = BlockCity::new(5).with_open_space(0.0, 1.0).generate(64, 48);

    assert!(count(&paved, CityTile::Plaza) > 0);
    assert_eq!(count(&paved, CityTile::Park), 0);
}

#[test]
fn empty_maps_stay_empty() {
    for (width, height) in [(0, 0), (64, 0), (0, 48)] {
        let city = BlockCity::new(1).with_river(true).generate(width, height);
        assert_eq!(city.iter().count(), 0);
    }
}
