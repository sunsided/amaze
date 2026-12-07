//! The `gen-dungeon` subcommand: tile dungeons printed as ASCII.

use crate::catalogue;
use amaze::dungeon::{
    DungeonGrid, DungeonType, DungeonWalkGenerator, RoomCorridorGenerator, TileType,
};
use amaze::preamble::{GetCoordinateBounds2D, GridCoord2D};
use amaze::registry::{Category, Map};
use clap::{Arg, ArgAction, ArgMatches, Command, value_parser};

/// The classic dungeon types, which are not in the registry.
const CLASSIC: [&str; 4] = ["caverns", "rooms", "winding", "chambers"];

/// Returns the definition of the `gen-dungeon` subcommand.
pub fn command() -> Command {
    Command::new("gen-dungeon")
        .about("Generate a dungeon.")
        .arg(
            Arg::new("type")
                .short('t')
                .long("type")
                .help("selects the dungeon type: a classic type or a dungeon id from `list`")
                .display_order(0)
                .default_value("rooms")
                .value_parser(catalogue::choices(&CLASSIC, Category::Dungeon))
                .action(ArgAction::Set),
        )
        .arg(
            Arg::new("seed")
                .short('s')
                .long("seed")
                .help("selects the seed to use")
                .display_order(1)
                .value_parser(value_parser!(u64))
                .action(ArgAction::Set),
        )
        .arg(
            usize_arg("width", "selects the width of the dungeon", 2, "40")
                .short('W')
                .value_parser(crate::side()),
        )
        .arg(
            usize_arg("height", "selects the height of the dungeon", 3, "30")
                .short('H')
                .value_parser(crate::side()),
        )
        .arg(
            usize_arg(
                "floor-count",
                "target number of floor tiles to generate",
                4,
                "200",
            )
            .short('f'),
        )
        .arg(
            Arg::new("winding-probability")
                .short('p')
                .long("winding-probability")
                .help("winding probability (0-99), only affects winding type")
                .display_order(5)
                .default_value("50")
                .value_parser(value_parser!(u8).range(0..=99))
                .action(ArgAction::Set),
        )
        .args(walk_args())
}

/// Returns the arguments that tune the walk-based dungeon types only.
fn walk_args() -> [Arg; 5] {
    [
        usize_arg(
            "long-walk-min",
            "minimum long walk distance (only affects rooms/winding types)",
            6,
            "9",
        ),
        usize_arg(
            "long-walk-max",
            "maximum long walk distance (exclusive, only affects rooms/winding types)",
            7,
            "18",
        ),
        Arg::new("dynamic")
            .long("dynamic")
            .help("enable dynamic grid resizing (starts small, expands as needed)")
            .display_order(8)
            .action(ArgAction::SetTrue),
        usize_arg(
            "initial-size",
            "initial grid size when dynamic resize is enabled",
            9,
            "32",
        ),
        usize_arg(
            "trim-padding",
            "padding around final trimmed dungeon",
            10,
            "0",
        ),
    ]
}

/// Returns a long `usize` argument named `id` with a default value.
fn usize_arg(id: &'static str, help: &'static str, order: usize, default: &'static str) -> Arg {
    Arg::new(id)
        .long(id)
        .help(help)
        .display_order(order)
        .default_value(default)
        .value_parser(value_parser!(usize))
        .action(ArgAction::Set)
}

/// Runs the `gen-dungeon` subcommand with its parsed arguments.
pub fn run(args: &ArgMatches) {
    let seed: u64 = *args.get_one::<u64>("seed").unwrap_or(&0u64);
    let size = |name: &str| *args.get_one::<usize>(name).expect("defaulted");
    let dungeon_type = args.get_one::<String>("type").expect("defaulted");

    // Chambers uses the placement-based RoomCorridorGenerator; the other
    // classic types use the walk-based DungeonWalkGenerator.
    let dungeon = match dungeon_type.as_str() {
        "chambers" => RoomCorridorGenerator::new_from_seed(seed)
            .with_trim_padding(size("trim-padding"))
            .generate(size("width"), size("height")),
        "caverns" => walk_dungeon(args, DungeonType::Caverns, seed),
        "rooms" => walk_dungeon(args, DungeonType::Rooms, seed),
        "winding" => walk_dungeon(args, DungeonType::Winding, seed),
        id => registered_dungeon(id, seed, size("width"), size("height")),
    };

    println!("{}", render_dungeon(&dungeon));
}

/// Generates a dungeon with the registered generator `id`, every parameter at its default.
fn registered_dungeon(id: &str, seed: u64, width: usize, height: usize) -> DungeonGrid {
    let seed = catalogue::seed_or_random(seed);
    match catalogue::generate(id, seed, width, height) {
        Map::Dungeon(dungeon) => dungeon,
        _ => catalogue::fail(&format!("{id} does not draw a tile dungeon")),
    }
}

/// Generates a walk-based dungeon of `dungeon_type` as the arguments configure it.
fn walk_dungeon(args: &ArgMatches, dungeon_type: DungeonType, seed: u64) -> DungeonGrid {
    let size = |name: &str| *args.get_one::<usize>(name).expect("defaulted");
    let winding_probability = *args
        .get_one::<u8>("winding-probability")
        .expect("defaulted");

    DungeonWalkGenerator::new_from_seed(dungeon_type, seed)
        .with_winding_probability(winding_probability)
        .with_long_walk_range(size("long-walk-min"), size("long-walk-max"))
        .with_dynamic_resize(args.get_flag("dynamic"))
        .with_initial_grid_size(size("initial-size"))
        .with_trim_padding(size("trim-padding"))
        .generate(size("width"), size("height"), size("floor-count"))
}

/// Draws a dungeon as one character per tile: `#` wall, `.` floor, `E` exit,
/// `~` water and a space for empty tiles.
fn render_dungeon(dungeon: &DungeonGrid) -> String {
    let mut output = String::new();

    for y in 0..dungeon.height() {
        for x in 0..dungeon.width() {
            let coord = GridCoord2D::new(x, y);
            let tile = dungeon.get(coord).expect("coord in bounds");
            let ch = match tile {
                TileType::Wall => '#',
                TileType::Floor if dungeon.exit() == Some(coord) => 'E',
                TileType::Floor => '.',
                TileType::Empty => ' ',
                TileType::Water => '~',
            };
            output.push(ch);
        }

        output.push('\n');
    }

    output
}
