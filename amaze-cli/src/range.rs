//! The `range` subcommand: texture metrics of many seeds as CSV.

use amaze::generators::{
    AldousBroder, HuntAndKill, Kruskal, MazeGenerator, Prim, RecursiveBacktracker, TruePrim, Wilson,
};
use amaze::stats::Texture;
use amaze::topology::SquareTopology;
use clap::builder::RangedU64ValueParser;
use clap::{Arg, ArgAction, ArgMatches, Command, value_parser};

/// The generators the `range` subcommand can sample.
const RANGE_ALGORITHMS: [&str; 7] = [
    "recursive-backtracker",
    "wilson",
    "kruskal",
    "prim",
    "true-prim",
    "hunt-and-kill",
    "aldous-broder",
];

/// Returns the definition of the `range` subcommand.
pub fn command() -> Command {
    Command::new("range")
        .about("Print the texture metrics of many seeds as CSV, for expressive-range plots.")
        .arg(
            Arg::new("algorithm")
                .short('a')
                .long("algorithm")
                .help("selects the algorithm to sample")
                .default_value("recursive-backtracker")
                .value_parser(RANGE_ALGORITHMS)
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
        let topology = SquareTopology::new(width, height);
        let maze = match algorithm {
            "wilson" => Wilson::new(seed).generate(topology),
            "kruskal" => Kruskal::new(seed).generate(topology),
            "prim" => Prim::new(seed).generate(topology),
            "true-prim" => TruePrim::new(seed).generate(topology),
            "hunt-and-kill" => HuntAndKill::new(seed).generate(topology),
            "aldous-broder" => AldousBroder::new(seed).generate(topology),
            _ => RecursiveBacktracker::new(seed).generate(topology),
        };
        println!("{seed},{}", Texture::measure(&maze).to_csv_row());
    }
}
