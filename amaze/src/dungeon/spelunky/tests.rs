//! Tests of template-path levels.

use super::TemplateLevel;
use super::templates::{HEIGHT, TEMPLATES, WIDTH, instantiate, is_connected, rows, side_of, sides};
use rand::SeedableRng;
use rand::rngs::StdRng;

#[test]
fn templates_have_the_right_size_and_exit_places() {
    for template in TEMPLATES {
        let rows = rows(template);
        assert_eq!(rows.len(), HEIGHT);
        for (y, row) in rows.iter().enumerate() {
            assert_eq!(row.len(), WIDTH, "{template}");
            for (x, &tile) in row.iter().enumerate() {
                let on_border = x == 0 || y == 0 || x == WIDTH - 1 || y == HEIGHT - 1;
                let exit_place = (y == 0 || y == HEIGHT - 1) && (x == 4 || x == 5)
                    || (x == 0 || x == WIDTH - 1) && (y == 3 || y == 4);
                assert_eq!(
                    tile == b'x',
                    exit_place && side_of(x, y) & sides(template) != 0,
                    "{template}"
                );
                assert!(!on_border || tile == b'#' || tile == b'x', "{template}");
            }
        }
    }
}

#[test]
fn rooms_stay_connected_with_every_exit_set() {
    let mut rng = StdRng::seed_from_u64(1);
    for template in TEMPLATES {
        for open in 0..16 {
            let open = open & sides(template);
            for _ in 0..20 {
                assert!(
                    is_connected(&instantiate(template, open, &mut rng)),
                    "{template} {open}"
                );
            }
        }
    }
}

#[test]
fn the_exit_is_reachable_and_every_floor_too() {
    for (index, seed) in (0..40).enumerate() {
        let dungeon = TemplateLevel::new(seed)
            .with_rooms(1 + index % 5, 1 + (index / 5) % 5)
            .generate();
        let exit = dungeon.exit().unwrap();

        assert_eq!(
            dungeon.reachable_floors(exit).len(),
            dungeon.floor_count(),
            "seed {seed}"
        );
    }
}

#[test]
fn the_exit_is_in_the_bottom_row() {
    for seed in 0..20 {
        let dungeon = TemplateLevel::new(seed).generate();

        assert!(dungeon.exit().unwrap().y >= 3 * HEIGHT);
    }
}

#[test]
fn same_seed_gives_same_level() {
    let tiles = |seed| {
        let mut floors: Vec<_> = TemplateLevel::new(seed).generate().floor_iter().collect();
        floors.sort_unstable_by_key(|c| (c.y, c.x));
        floors
    };

    assert_eq!(tiles(2), tiles(2));
    assert_ne!(tiles(2), tiles(3));
}
