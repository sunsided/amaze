//! Tests of land-use growth.

use super::{LandUseGrowth, Zone, ZonedCity};
use crate::city::CityTile;
use crate::collections::{HashSet, VecDeque};
use crate::grid_coord_2d::GridCoord2D;

/// Returns the number of road tiles 4-connected to the first one, and all road tiles.
fn roads(town: &ZonedCity) -> (usize, usize) {
    let all: HashSet<GridCoord2D> = town
        .city
        .iter()
        .filter(|(_, t)| t.road().is_some())
        .map(|(c, _)| c)
        .collect();
    let start = *all.iter().min_by_key(|c| (c.y, c.x)).expect("some road");
    let mut seen = HashSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some(at) = queue.pop_front() {
        for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
            let (Some(x), Some(y)) = (at.x.checked_add_signed(dx), at.y.checked_add_signed(dy))
            else {
                continue;
            };
            let next = GridCoord2D::new(x, y);
            if all.contains(&next) && seen.insert(next) {
                queue.push_back(next);
            }
        }
    }

    (seen.len(), all.len())
}

/// Returns the mean distance of `zone`'s tiles from the map centre, in tiles.
#[expect(clippy::cast_precision_loss, reason = "test maps are small")]
fn mean_distance(town: &ZonedCity, zone: Zone, width: usize, height: usize) -> f64 {
    let tiles: Vec<f64> = (0..town.zones.len())
        .filter(|&i| town.zones[i] == Some(zone))
        .map(|i| {
            let (x, y) = ((i % width) as f64, (i / width) as f64);
            (x - width as f64 / 2.0).hypot(y - height as f64 / 2.0)
        })
        .collect();

    tiles.iter().sum::<f64>() / tiles.len() as f64
}

#[test]
fn the_town_is_zoned_and_its_roads_connected() {
    let town = LandUseGrowth::new(4).generate(80, 60);
    let (reached, all) = roads(&town);
    let count = |zone| town.zones.iter().filter(|z| **z == Some(zone)).count();

    assert_eq!(reached, all);
    assert!(count(Zone::Residential) > count(Zone::Commercial));
    assert!(count(Zone::Industrial) > 0 && count(Zone::Park) > 0);
    assert!(
        mean_distance(&town, Zone::Commercial, 80, 60)
            < mean_distance(&town, Zone::Industrial, 80, 60)
    );
}

#[test]
fn zones_match_the_tiles() {
    let town = LandUseGrowth::new(9).with_ticks(30).generate(60, 40);
    for (coord, tile) in town.city.iter() {
        let zoned = town.zone(coord).is_some();
        let built = matches!(tile, CityTile::Building { .. } | CityTile::Park);

        assert_eq!(zoned, built, "{coord:?}");
    }
}

#[test]
fn shorter_growth_is_a_prefix_of_longer_growth() {
    let short = LandUseGrowth::new(2).with_ticks(10).generate(50, 40);
    let long = LandUseGrowth::new(2).with_ticks(20).generate(50, 40);
    // Heights grow with density, so compare zones, which never change once set.
    for (i, zone) in short.zones.iter().enumerate() {
        if zone.is_some() {
            assert_eq!(*zone, long.zones[i]);
        }
    }

    assert_eq!(
        LandUseGrowth::new(2).generate(8, 40).zones,
        vec![None; 8 * 40]
    );
}
