//! Splits a dungeon's floor into zones of nearly equal size and prints them as letters.
//!
//! Run with `cargo run -p amaze --example zones --release [zones]`.

use amaze::dungeon::{BspDungeon, TileType};
use amaze::preamble::GridCoord2D;
use amaze::topology::{Masked, SquareTopology};
use amaze::zones::partition;

/// Cuts the floor of a BSP dungeon into zones (5 unless given) within 10 % of equal size.
fn main() {
    let count = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(5);
    let (width, height) = (64, 32);
    let dungeon = BspDungeon::new(3).generate(width, height);
    let floor = Masked::new(SquareTopology::new(width, height), |c| {
        dungeon.is_floor(GridCoord2D::new(c % width, c / width))
    });
    let zones = partition(&floor, count, 0.1, 1).expect("the floor is connected and splits");

    for y in 0..height {
        let row: String = (0..width)
            .map(|x| match floor.cell_of(y * width + x) {
                Some(cell) => char::from(b'a' + u8::try_from(zones[cell]).unwrap_or(25)),
                None if dungeon
                    .get(GridCoord2D::new(x, y))
                    .is_some_and(TileType::is_wall) =>
                {
                    '#'
                }
                None => ' ',
            })
            .collect();
        println!("{row}");
    }
}
