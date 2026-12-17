//! Tests of `TinyKeep` dungeons.

use super::delaunay::delaunay_edges;
use super::{Area, TinyKeep, separate};

#[test]
fn delaunay_of_a_square_has_five_edges() {
    let edges = delaunay_edges(&[(0.0, 0.0), (10.0, 0.1), (0.2, 10.0), (10.3, 10.4)]);

    assert_eq!(edges.len(), 5, "{edges:?}");
}

#[test]
fn delaunay_of_a_grid_is_planar_sized() {
    let points: Vec<(f64, f64)> = (0..36)
        .map(|i| {
            (
                f64::from(i % 6) * 7.0 + f64::from(i) * 0.01,
                f64::from(i / 6) * 5.0,
            )
        })
        .collect();
    let edges = delaunay_edges(&points);

    // A triangulation of n points with h of them on the convex hull's boundary has exactly
    // 3n - 3 - h edges; the 20 perimeter points of the 6 x 6 grid lie on the boundary.
    assert_eq!(edges.len(), 3 * 36 - 3 - 20);
}

#[test]
fn separation_leaves_a_wall_between_rooms() {
    let rooms = (0..30).map(|i| Area::new(i % 3, i % 5, 5, 4)).collect();
    let rooms = separate(rooms);

    for (i, a) in rooms.iter().enumerate() {
        for b in &rooms[i + 1..] {
            let (x, y) = a.overlap(*b, 1);
            assert!(x <= 0 || y <= 0, "{a:?} and {b:?} touch");
        }
    }
}

#[test]
fn every_floor_is_reachable() {
    for seed in 0..25 {
        let dungeon = TinyKeep::new(seed).generate();
        let exit = dungeon.exit().unwrap();

        assert!(dungeon.floor_count() > 100);
        assert_eq!(
            dungeon.reachable_floors(exit).len(),
            dungeon.floor_count(),
            "seed {seed}"
        );
    }
}

#[test]
fn loops_add_corridors() {
    let corridors = |share| {
        let mut steps = Vec::new();
        TinyKeep::new(4)
            .with_loop_share(share)
            .generate_with(&mut steps);
        steps
            .iter()
            .filter(|s| {
                matches!(
                    s,
                    crate::dungeon::DungeonGenerationStep::PlaceCorridor { .. }
                )
            })
            .count()
    };

    assert!(corridors(1.0) > corridors(0.0));
}

#[test]
fn same_seed_gives_same_dungeon() {
    let tiles = |seed| {
        let mut floors: Vec<_> = TinyKeep::new(seed).generate().floor_iter().collect();
        floors.sort_unstable_by_key(|c| (c.y, c.x));
        floors
    };

    assert_eq!(tiles(3), tiles(3));
    assert_ne!(tiles(3), tiles(4));
}

#[test]
fn no_rooms_give_an_empty_dungeon() {
    let dungeon = TinyKeep::new(1).with_rooms(0, 5).generate();

    assert_eq!(dungeon.floor_count(), 0);
    assert_eq!(dungeon.exit(), None);
}

#[test]
fn a_single_room_is_a_dungeon() {
    let dungeon = TinyKeep::new(1).with_rooms(1, 5).generate();
    let exit = dungeon.exit().unwrap();

    assert!(dungeon.floor_count() >= 9);
    assert_eq!(dungeon.reachable_floors(exit).len(), dungeon.floor_count());
}
