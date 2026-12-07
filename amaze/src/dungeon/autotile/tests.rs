//! Tests of the autotiling masks.

use super::{BLOB_MASKS, BLOB_TILE_COUNT, blob_mask, blob_tile};
use crate::dungeon::{DungeonGrid, TileType};
use crate::grid_coord_2d::GridCoord2D;

#[test]
fn blob_reduction_has_47_idempotent_classes() {
    let mut tiles: Vec<usize> = (0..=255).map(blob_tile).collect();
    tiles.sort_unstable();
    tiles.dedup();

    assert_eq!(tiles.len(), BLOB_TILE_COUNT);
    for mask in 0..=255 {
        assert_eq!(blob_mask(blob_mask(mask)), blob_mask(mask));
        assert_eq!(BLOB_MASKS[blob_tile(mask)], blob_mask(mask));
    }
}

#[test]
fn corners_count_only_between_matching_edges() {
    assert_eq!(blob_tile(0), 0);
    assert_eq!(blob_tile(0xFF), BLOB_TILE_COUNT - 1);
    // North + northeast + east keeps the corner; dropping east drops it.
    assert_eq!(blob_mask(0b0000_0111), 0b0000_0111);
    assert_eq!(blob_mask(0b0000_0011), 0b0000_0001);
    // Northwest wraps around: west (bit 6) and north (bit 0).
    assert_eq!(blob_mask(0b1100_0001), 0b1100_0001);
}

/// Builds a grid from rows of `#` (wall), `.` (floor) and ` ` (empty).
fn grid(rows: &[&str]) -> DungeonGrid {
    let mut grid = DungeonGrid::new(rows[0].len(), rows.len());
    for (y, row) in rows.iter().enumerate() {
        for (x, c) in row.chars().enumerate() {
            let tile = match c {
                '#' => TileType::Wall,
                '.' => TileType::Floor,
                _ => TileType::Empty,
            };
            grid.set(GridCoord2D::new(x, y), tile);
        }
    }

    grid
}

#[test]
fn masks_read_neighbours_clockwise_from_north() {
    let grid = grid(&["#..", ".#.", "..#"]);
    let walls = |tile: Option<TileType>| tile == Some(TileType::Wall);

    assert_eq!(
        grid.neighbour_mask8(GridCoord2D::new(1, 1), walls),
        0b1000_1000
    );
    assert_eq!(grid.neighbour_mask4(GridCoord2D::new(1, 1), walls), 0);
    assert_eq!(
        grid.neighbour_mask4(GridCoord2D::new(0, 1), |t| t == Some(TileType::Floor)),
        0b0100
    );
}

#[test]
fn border_walls_join_the_outside() {
    let grid = grid(&["###", "#.#", "###"]);

    // The top-left corner wall touches the outside on three sides and walls on two.
    let corner = grid.wall_blob_tile(GridCoord2D::new(0, 0));
    let expected = blob_mask(!0b0000_1000);
    assert_eq!(BLOB_MASKS[corner], expected);
}

#[test]
fn place_walls8_seals_diagonal_contacts() {
    let mut grid = grid(&["   ", " . ", "   "]);
    grid.place_walls8();

    for y in 0..3 {
        for x in 0..3 {
            let expected = if (x, y) == (1, 1) {
                TileType::Floor
            } else {
                TileType::Wall
            };
            assert_eq!(grid.get(GridCoord2D::new(x, y)), Some(expected));
        }
    }
}
