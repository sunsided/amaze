//! Tests of the island generator.

use super::{Islands, MIN_SIDE};
use crate::collections::BTreeSet;
use crate::dungeon::{DungeonGenerationStep, DungeonGrid, TileType};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};

/// Returns the tiles of every island of `map`.
fn islands(map: &DungeonGrid) -> Vec<Vec<GridCoord2D>> {
    let mut rest: BTreeSet<GridCoord2D> = map.floor_iter().collect();
    let mut islands = Vec::new();
    while let Some(&start) = rest.first() {
        let island = map.reachable_floors(start);
        for coord in &island {
            rest.remove(coord);
        }

        islands.push(island);
    }

    islands
}

/// Returns the share of its bounding box that `island` covers.
#[expect(
    clippy::cast_precision_loss,
    reason = "tile counts of a test map stay far below 2^52, so the casts to f64 are exact"
)]
fn fill(island: &[GridCoord2D]) -> f64 {
    let span = |axis: fn(&GridCoord2D) -> usize| {
        let (min, max) = island
            .iter()
            .map(axis)
            .fold((usize::MAX, 0), |(lo, hi), v| (lo.min(v), hi.max(v)));
        max - min + 1
    };

    island.len() as f64 / (span(|c| c.x) * span(|c| c.y)) as f64
}

#[test]
fn maps_are_separate_islands_in_enough_water() {
    for seed in 0..30 {
        let map = Islands::new(seed).generate(100, 80);
        assert_eq!(map, Islands::new(seed).generate(100, 80));
        assert!(islands(&map).len() >= 2, "seed {seed}");
        assert!(map.floor_count() * 2 <= 100 * 80, "seed {seed}");
        assert!(map.exit().is_some_and(|exit| map.is_floor(exit)));

        for y in 0..80 {
            for x in 0..100 {
                let tile = map.get(GridCoord2D::new(x, y)).unwrap();
                let border = x == 0 || y == 0 || x == 99 || y == 79;
                assert!(
                    tile == TileType::Water || tile == TileType::Floor && !border,
                    "seed {seed}: {tile:?} at {x}, {y}"
                );
            }
        }
    }
}

/// Islands are about as compact as the hand-made ones of Unknown Horizons, which cover 0.61
/// to 0.79 of their bounding boxes.
#[test]
#[expect(
    clippy::cast_precision_loss,
    reason = "20 samples convert to f64 exactly"
)]
fn islands_are_compact_at_every_size() {
    for size in [8, 20, 40, 70] {
        let fills: Vec<f64> = (0..20)
            .flat_map(|seed| islands(&Islands::new(seed).with_size(size).generate(150, 150)))
            .map(|island| fill(&island))
            .collect();
        let mean = fills.iter().sum::<f64>() / fills.len() as f64;

        assert!((0.55..=0.85).contains(&mean), "size {size}: {mean}");
    }
}

#[test]
fn small_maps_hold_one_island_or_none() {
    for (width, height) in [(0, 0), (1, 40), (5, 5), (MIN_SIDE + 1, 40)] {
        let map = Islands::new(1).generate(width, height);
        assert_eq!((map.floor_count(), map.exit()), (0, None));
        assert_eq!((map.width(), map.height()), (width, height));
    }

    for seed in 0..50 {
        let map = Islands::new(seed)
            .with_size(usize::MAX)
            .with_water(1.0)
            .generate(10, 10);
        assert!(map.floor_count() <= 64);
    }
}

/// Replaying the steps draws the map, one step per tile.
#[test]
fn steps_replay_the_map() {
    let mut steps: Vec<DungeonGenerationStep> = Vec::new();
    let map = Islands::new(5).generate_with(60, 50, &mut steps);
    let mut replayed = DungeonGrid::new(60, 50);
    for step in &steps {
        match step {
            DungeonGenerationStep::PlaceWater { coord } => replayed.set(*coord, TileType::Water),
            DungeonGenerationStep::PlaceFloor { coord } => replayed.set(*coord, TileType::Floor),
            DungeonGenerationStep::SetExit { coord } => replayed.set_exit(*coord),
            _ => {}
        }
    }

    assert_eq!(replayed, map);
    assert_eq!(
        steps.len(),
        60 * 50 + 2,
        "every tile, the exit and completion"
    );
}
