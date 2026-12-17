//! Small ASCII samples for the [`OverlappingModel`](super::OverlappingModel), and a
//! tileset for the tiled [`Wfc`](super::Wfc) and [`BlockSynthesis`](super::BlockSynthesis).

use super::{Tile, Tileset};

/// Four rooms joined by doorways in their dividing walls: `#` wall, `.` floor.
pub const DUNGEON: &str = "\
##########
#....#...#
#....#...#
#........#
#....#...#
###.####.#
#......#.#
#......#.#
#........#
##########
";

/// Rounded caves: `#` rock, `.` floor.
pub const CAVE: &str = "\
##########
###....###
##......##
#...##...#
#..####..#
#...##...#
##......##
###....###
##########
";

/// City blocks: `=` road, `B` building, `p` park.
pub const CITY: &str = "\
==========
=BBB=BBBB=
=BBB=BBBB=
=BBB=pppp=
==========
=BB=BBBBB=
=BB=BBBBB=
==========
";

/// Returns the 16 road pieces of a square grid, one per mask of the four sides: socket 1
/// where a road leaves the tile, north, east, south and west by bits 0 to 3, so tile `m`
/// has the roads of mask `m`. The empty tile weighs 4, the others 1.
///
/// # Panics
///
/// Does not panic in practice: the 16 tiles always form a valid tileset.
#[must_use]
pub fn roads() -> Tileset {
    let tiles = (0..16_u32).map(|mask| {
        Tile::new(
            if mask == 0 { 4.0 } else { 1.0 },
            (0..4).map(|bit| (mask >> bit) & 1).collect(),
        )
    });

    Tileset::new(tiles.collect()).expect("16 four-socket tiles form a tileset")
}
