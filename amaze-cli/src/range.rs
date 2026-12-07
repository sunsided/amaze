//! The `range` subcommand: texture metrics of many seeds as CSV.

use crate::catalogue;
use amaze::registry::{Category, Map};
use amaze::stats::Texture;
use clap::builder::RangedU64ValueParser;
use clap::{Arg, ArgAction, ArgMatches, Command, value_parser};

/// Returns the definition of the `range` subcommand.
pub fn command() -> Command {
    Command::new("range")
        .about("Print the texture metrics of many seeds as CSV, for expressive-range plots.")
        .arg(
            Arg::new("algorithm")
                .short('a')
                .long("algorithm")
                .help("selects the algorithm to sample: a maze id from `list`")
                .default_value("recursive-backtracker")
                .value_parser(catalogue::choices(&[], Category::Maze))
                .action(ArgAction::Set),
        )
        .arg(
            Arg::new("count")
                .short('n')
                .long("count")
                .help("number of seeds, counting up from --seed")
                .default_value("100")
                .value_parser(value_parser!(u64))
                .action(ArgAction::Set),
        )
        .arg(
            Arg::new("seed")
                .short('s')
                .long("seed")
                .help("first seed")
                .default_value("0")
                .value_parser(value_parser!(u64))
                .action(ArgAction::Set),
        )
        .arg(size_arg("width", 'W', "maze width in cells"))
        .arg(size_arg("height", 'H', "maze height in cells"))
}

/// Returns a positive maze dimension argument that defaults to 20.
fn size_arg(id: &'static str, short: char, help: &'static str) -> Arg {
    Arg::new(id)
        .short(short)
        .long(id)
        .help(help)
        .default_value("20")
        .value_parser(RangedU64ValueParser::<usize>::new().range(1..))
        .action(ArgAction::Set)
}

/// Runs the `range` subcommand with its parsed arguments.
pub fn run(args: &ArgMatches) {
    let get = |name: &str| *args.get_one::<u64>(name).expect("defaulted");
    let size = |name: &str| *args.get_one::<usize>(name).expect("defaulted");
    let algorithm = args.get_one::<String>("algorithm").expect("defaulted");
    print_range(
        algorithm,
        get("seed"),
        get("count"),
        size("width"),
        size("height"),
    );
}

/// Prints a CSV row of texture metrics for each of `count` seeds from `first`.
fn print_range(algorithm: &str, first: u64, count: u64, width: usize, height: usize) {
    println!("seed,{}", Texture::CSV_HEADER);
    for seed in first..first.saturating_add(count) {
        let Map::Maze(maze) = catalogue::generate(algorithm, seed, width, height) else {
            catalogue::fail(&format!("{algorithm} does not draw a square maze"));
        };

        println!("{seed},{}", Texture::measure(&maze).to_csv_row());
    }
}
