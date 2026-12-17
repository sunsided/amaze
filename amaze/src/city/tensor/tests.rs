//! Tests of tensor-field streets.

use super::TensorStreets;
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
fn streets_form_one_network_of_both_families() {
    for seed in 0..8 {
        let city = TensorStreets::new(seed).generate(96, 64);
        let classes: HashSet<RoadClass> = city.iter().filter_map(|(_, t)| t.road()).collect();
        let roads = city.iter().filter(|(_, t)| t.road().is_some()).count();

        assert_eq!(road_components(&city), 1, "seed {seed}");
        assert!(
            classes.contains(&RoadClass::Arterial) && classes.contains(&RoadClass::Street),
            "seed {seed}"
        );
        assert!(roads > 600, "seed {seed}: {roads}");
    }
}

#[test]
fn tighter_spacing_traces_more_streets() {
    let roads = |minor| {
        TensorStreets::new(2)
            .with_spacing(12.0, minor)
            .generate(96, 64)
            .iter()
            .filter(|&(_, t)| t == CityTile::Road(RoadClass::Street))
            .count()
    };

    assert!(roads(4.0) > roads(10.0));
}

#[test]
fn the_basis_mix_shapes_the_streets() {
    let grid = TensorStreets::new(4).with_bases(1, 0).generate(64, 48);
    let radial = TensorStreets::new(4).with_bases(0, 1).generate(64, 48);
    let bare = TensorStreets::new(4).with_bases(0, 0).generate(64, 48);

    assert_ne!(grid, radial);
    assert!(bare.iter().any(|(_, t)| t.road().is_some()));
}

#[test]
fn tiny_maps_stay_empty() {
    assert!(
        TensorStreets::new(1)
            .generate(4, 4)
            .iter()
            .all(|(_, t)| t.road().is_none())
    );
}

#[test]
fn same_seed_gives_same_streets() {
    assert_eq!(
        TensorStreets::new(8).generate(64, 48),
        TensorStreets::new(8).generate(64, 48)
    );
    assert_ne!(
        TensorStreets::new(8).generate(64, 48),
        TensorStreets::new(9).generate(64, 48)
    );
}
