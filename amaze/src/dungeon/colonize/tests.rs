//! Tests of space colonization.

use super::{Attractors, SpaceColonization};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D, line4};

#[test]
fn networks_are_connected_and_spread_out() {
    for attractors in [Attractors::Uniform, Attractors::Noise] {
        for seed in 0..6 {
            let dungeon = SpaceColonization::new(seed)
                .with_attractors(attractors)
                .generate(60, 40);
            let exit = dungeon.exit().unwrap();
            let floors: Vec<_> = dungeon.floor_iter().collect();
            let (min_x, max_x) = (
                floors.iter().map(|c| c.x).min().unwrap(),
                floors.iter().map(|c| c.x).max().unwrap(),
            );

            assert_eq!(
                dungeon.reachable_floors(exit).len(),
                floors.len(),
                "{attractors:?} seed {seed}"
            );
            assert!(
                floors.len() > 300 && floors.len() < 60 * 40 / 2,
                "{attractors:?} seed {seed}: {}",
                floors.len()
            );
            assert!(
                max_x - min_x > 30,
                "{attractors:?} seed {seed}: spans {min_x}..{max_x}"
            );
            assert!(floors.iter().all(|c| c.x > 0
                && c.y > 0
                && c.x + 1 < dungeon.width()
                && c.y + 1 < dungeon.height()));
        }
    }
}

#[test]
fn a_wider_trunk_digs_more() {
    let floors = |trunk| {
        SpaceColonization::new(4)
            .with_trunk(trunk)
            .generate(60, 40)
            .floor_count()
    };

    assert!(floors(3) > floors(0));
}

#[test]
fn lines_are_four_connected() {
    let line = line4(GridCoord2D::new(2, 9), GridCoord2D::new(9, 4));

    assert_eq!(line.first(), Some(&GridCoord2D::new(2, 9)));
    assert_eq!(line.last(), Some(&GridCoord2D::new(9, 4)));
    assert_eq!(line.len(), 7 + 5 + 1);
    assert!(
        line.windows(2)
            .all(|w| w[0].x.abs_diff(w[1].x) + w[0].y.abs_diff(w[1].y) == 1)
    );
}

#[test]
fn tiny_maps_and_no_attractors() {
    assert_eq!(SpaceColonization::new(1).generate(4, 4).floor_count(), 0);

    let bare = SpaceColonization::new(1)
        .with_count(0)
        .with_trunk(0)
        .generate(30, 20);
    assert_eq!(bare.floor_count(), 1);
}

#[test]
fn same_seed_gives_same_network() {
    let tiles = |seed| {
        let dungeon = SpaceColonization::new(seed).generate(50, 30);
        let mut floors: Vec<_> = dungeon.floor_iter().collect();
        floors.sort_unstable_by_key(|c| (c.y, c.x));
        (floors, dungeon.exit())
    };

    assert_eq!(tiles(6), tiles(6));
    assert_ne!(tiles(6), tiles(7));
}
