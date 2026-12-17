//! Tests of medieval towns.

use super::MedievalTown;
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

/// Returns the distance of `c` from the centre tile `(40, 40)` of an 80 × 80 map, in
/// tiles.
#[expect(clippy::cast_precision_loss, reason = "test maps are 80 tiles wide")]
fn from_centre(c: GridCoord2D) -> f64 {
    (c.x as f64 - 40.0).hypot(c.y as f64 - 40.0)
}

/// Returns the tiles reachable from the town's middle without crossing the wall or a gate
/// road.
fn inside_without_gates(city: &CityGrid) -> HashSet<GridCoord2D> {
    let passable = |t: CityTile| t != CityTile::Wall && t.road() != Some(RoadClass::Arterial);
    // The gate roads cut the inside into sectors, so the flood starts in all of them.
    let mut seen: HashSet<GridCoord2D> = city
        .iter()
        .filter(|&(c, t)| passable(t) && from_centre(c) < 20.0)
        .map(|(c, _)| c)
        .collect();
    let mut queue: VecDeque<GridCoord2D> = seen.iter().copied().collect();
    while let Some(at) = queue.pop_front() {
        for slot in 0..4 {
            if let Some(next) = city.neighbour(at, slot) {
                if city.get(next).is_some_and(passable) && seen.insert(next) {
                    queue.push_back(next);
                }
            }
        }
    }

    seen
}

#[test]
fn towns_are_walled_and_connected() {
    for seed in 0..8 {
        let town = MedievalTown::new(seed).generate(80, 80);
        let lots: HashSet<u32> = town
            .iter()
            .filter_map(|(_, t)| match t {
                CityTile::Building { lot, .. } => Some(lot),
                _ => None,
            })
            .collect();

        assert_eq!(road_components(&town), 1, "seed {seed}");
        assert!(lots.len() > 30, "seed {seed}: {} lots", lots.len());
        assert_eq!(
            town.get(GridCoord2D::new(40, 40)).and_then(CityTile::road),
            Some(RoadClass::Arterial)
        );
        let inside = inside_without_gates(&town);
        let farthest = inside.iter().map(|c| from_centre(*c)).fold(0.0, f64::max);
        assert!(
            inside.len() > 400,
            "seed {seed}: only {} inside",
            inside.len()
        );
        assert!(farthest < 33.0, "seed {seed}: the wall leaks to {farthest}");
    }
}

/// Returns how many separate groups of arterial tiles cross the wall's band on an
/// 80 × 80 map: one per gate.
fn gates(city: &CityGrid) -> usize {
    let band = |c: GridCoord2D| {
        let distance = from_centre(c);
        (30.0..32.0).contains(&distance)
    };
    let crossing: HashSet<GridCoord2D> = city
        .iter()
        .filter(|&(c, t)| band(c) && t.road() == Some(RoadClass::Arterial))
        .map(|(c, _)| c)
        .collect();
    let mut seen = HashSet::new();
    let mut groups = 0;
    for &start in &crossing {
        if !seen.insert(start) {
            continue;
        }

        groups += 1;
        let mut queue = VecDeque::from([start]);
        while let Some(at) = queue.pop_front() {
            for slot in 0..4 {
                if let Some(next) = city.neighbour(at, slot).filter(|n| crossing.contains(n)) {
                    if seen.insert(next) {
                        queue.push_back(next);
                    }
                }
            }
        }
    }

    groups
}

#[test]
fn every_gate_opens_the_wall() {
    for count in [0, 3, 5] {
        assert_eq!(
            gates(&MedievalTown::new(3).with_gates(count).generate(80, 80)),
            count
        );
    }
}

#[test]
fn farmland_lies_outside() {
    let town = MedievalTown::new(1).generate(80, 80);
    let outside = |c: GridCoord2D| from_centre(c) > 33.0;

    assert!(
        town.iter()
            .filter(|&(c, _)| outside(c))
            .all(|(_, t)| t == CityTile::Park || t.road() == Some(RoadClass::Arterial))
    );
}

#[test]
fn small_maps_stay_empty() {
    assert!(
        MedievalTown::new(1)
            .generate(10, 10)
            .iter()
            .all(|(_, t)| t == CityTile::Empty)
    );
}

#[test]
fn same_seed_gives_same_town() {
    assert_eq!(
        MedievalTown::new(8).generate(64, 48),
        MedievalTown::new(8).generate(64, 48)
    );
    assert_ne!(
        MedievalTown::new(8).generate(64, 48),
        MedievalTown::new(9).generate(64, 48)
    );
}
