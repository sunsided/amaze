//! Tests of lot subdivision.

use super::Lots;
use crate::city::{BlockCity, CityGrid, CityTile, MedievalTown};
use crate::collections::{BTreeMap, HashSet, VecDeque};

/// Returns each lot's tiles.
fn lots(city: &CityGrid) -> BTreeMap<u32, Vec<crate::grid_coord_2d::GridCoord2D>> {
    let mut lots: BTreeMap<u32, Vec<_>> = BTreeMap::new();
    for (tile, t) in city.iter() {
        if let CityTile::Building { lot, .. } = t {
            lots.entry(lot).or_default().push(tile);
        }
    }

    lots
}

/// Returns whether `tiles` form one 4-connected group.
fn is_connected(city: &CityGrid, tiles: &[crate::grid_coord_2d::GridCoord2D]) -> bool {
    let set: HashSet<_> = tiles.iter().copied().collect();
    let mut seen = HashSet::from([tiles[0]]);
    let mut queue = VecDeque::from([tiles[0]]);
    while let Some(at) = queue.pop_front() {
        for slot in 0..4 {
            if let Some(next) = city.neighbour(at, slot).filter(|n| set.contains(n)) {
                if seen.insert(next) {
                    queue.push_back(next);
                }
            }
        }
    }

    seen.len() == tiles.len()
}

#[test]
fn every_lot_reaches_the_street_in_one_piece() {
    for seed in 0..6 {
        let mut city = BlockCity::new(seed).generate(96, 64);
        let count = Lots::new(seed).apply(&mut city);
        let lots = lots(&city);

        assert!(count > 100, "seed {seed}: {count} lots");
        for (lot, tiles) in &lots {
            let frontage = tiles.iter().any(|&t| {
                (0..4)
                    .filter_map(|s| city.neighbour(t, s))
                    .filter_map(|n| city.get(n))
                    .any(|n| n.road().is_some() || n == CityTile::Sidewalk)
            });

            assert!(frontage, "seed {seed}: lot {lot} has no frontage");
            assert!(
                is_connected(&city, tiles),
                "seed {seed}: lot {lot} is split"
            );
        }
    }
}

#[test]
fn big_lots_get_courtyards() {
    let mut town = MedievalTown::new(2).generate(80, 80);
    let parks_before = town.iter().filter(|&(_, t)| t == CityTile::Park).count();
    Lots::new(2)
        .with_width(9)
        .with_courtyard(30)
        .apply(&mut town);
    let parks_after = town.iter().filter(|&(_, t)| t == CityTile::Park).count();

    assert!(parks_after > parks_before);
}

#[test]
#[expect(
    clippy::cast_precision_loss,
    reason = "a map holds far fewer than 2^52 tiles"
)]
fn heights_rise_towards_the_centre() {
    let mut city = BlockCity::new(3).generate(96, 64);
    Lots::new(3).apply(&mut city);
    let height_at =
        |x: usize, y: usize| match city.get(crate::grid_coord_2d::GridCoord2D::new(x, y)) {
            Some(CityTile::Building { height, .. }) => Some(height),
            _ => None,
        };
    let mean = |tiles: Vec<Option<u8>>| {
        let heights: Vec<u8> = tiles.into_iter().flatten().collect();
        heights.iter().map(|&h| f64::from(h)).sum::<f64>() / heights.len() as f64
    };
    let middle = mean(
        (36..60)
            .flat_map(|x| (24..40).map(move |y| (x, y)))
            .map(|(x, y)| height_at(x, y))
            .collect(),
    );
    let corner = mean(
        (0..16)
            .flat_map(|x| (0..12).map(move |y| (x, y)))
            .map(|(x, y)| height_at(x, y))
            .collect(),
    );

    assert!(middle > corner, "{middle} vs {corner}");
}

#[test]
fn same_seed_gives_same_lots() {
    let lots = |seed| {
        let mut city = BlockCity::new(1).generate(64, 48);
        Lots::new(seed).apply(&mut city);
        city
    };

    assert_eq!(lots(4), lots(4));
}
