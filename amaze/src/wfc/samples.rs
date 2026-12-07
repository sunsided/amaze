//! Small ASCII samples for the [`OverlappingModel`](super::OverlappingModel).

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
