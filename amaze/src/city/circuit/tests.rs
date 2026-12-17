//! Tests of circuit boards.

use super::CircuitBoard;
use crate::city::{CityGrid, CityTile};
use crate::collections::{HashSet, VecDeque};
use crate::grid_coord_2d::GridCoord2D;

/// Returns the tiles reachable from `start` over traces and pads.
fn trace_from(city: &CityGrid, start: GridCoord2D) -> HashSet<GridCoord2D> {
    let wire = |t: CityTile| t.road().is_some() || t == CityTile::Plaza;
    let mut seen = HashSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some(at) = queue.pop_front() {
        for slot in 0..4 {
            if let Some(next) = city
                .neighbour(at, slot)
                .filter(|&n| city.get(n).is_some_and(wire))
            {
                if seen.insert(next) {
                    queue.push_back(next);
                }
            }
        }
    }

    seen
}

#[test]
fn every_pad_is_wired_to_another_pad() {
    for seed in 0..5 {
        let board = CircuitBoard::new(seed).generate(96, 64);
        let pads: Vec<GridCoord2D> = board
            .iter()
            .filter(|&(_, t)| t == CityTile::Plaza)
            .map(|(c, _)| c)
            .collect();

        assert!(pads.len() >= 20, "seed {seed}: {} pads", pads.len());
        for &pad in &pads {
            let reach = trace_from(&board, pad);
            assert!(
                pads.iter()
                    .any(|&other| other != pad && reach.contains(&other)),
                "seed {seed}: pad {pad:?} is unwired"
            );
        }
    }
}

#[test]
fn traces_never_cross_chips() {
    for seed in 0..5 {
        let board = CircuitBoard::new(seed).generate(96, 64);
        let mut chips: crate::collections::BTreeMap<u32, Vec<GridCoord2D>> =
            crate::collections::BTreeMap::new();
        for (tile, t) in board.iter() {
            if let CityTile::Building { lot, .. } = t {
                chips.entry(lot).or_default().push(tile);
            }
        }

        assert!(chips.len() >= 4, "seed {seed}: {} chips", chips.len());
        for tiles in chips.values() {
            let (x0, x1) = (
                tiles.iter().map(|c| c.x).min().unwrap(),
                tiles.iter().map(|c| c.x).max().unwrap(),
            );
            let (y0, y1) = (
                tiles.iter().map(|c| c.y).min().unwrap(),
                tiles.iter().map(|c| c.y).max().unwrap(),
            );
            assert_eq!(
                tiles.len(),
                (x1 - x0 + 1) * (y1 - y0 + 1),
                "seed {seed}: a trace cuts a chip"
            );
        }
    }
}

#[test]
fn small_boards_stay_empty() {
    assert!(
        CircuitBoard::new(1)
            .generate(10, 10)
            .iter()
            .all(|(_, t)| t == CityTile::Empty)
    );
}

#[test]
fn same_seed_gives_same_board() {
    assert_eq!(
        CircuitBoard::new(8).generate(64, 48),
        CircuitBoard::new(8).generate(64, 48)
    );
}
