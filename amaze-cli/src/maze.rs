//! The `gen` subcommand: mazes printed as Unicode art or as a PPM or PBM image.

use crate::catalogue;
#[cfg(feature = "generators-hex")]
use amaze::generators::{AldousBroder6, GrowingTree6, MazeGenerator6D, RecursiveBacktracker6};
use amaze::generators::{
    BinaryTree4, Eller4, GrowingTree4, HuntAndKill4, Kruskal4, MazeGenerator2D, MixedCell, Prim4,
    RecursiveBacktracker4, Sidewinder4, Wilson4,
};
use amaze::preamble::Wall4Grid;
#[cfg(feature = "generators-hex")]
use amaze::preamble::{HexCoord, Wall6Grid};
use amaze::registry::{Category, Map};
use amaze::renderers::{ImageRenderer, RenderStyle, UnicodeRenderer};
use clap::builder::ValueParser;
use clap::{Arg, ArgAction, ArgMatches, Command, value_parser};

/// Returns the definition of the `gen` subcommand.
pub fn command() -> Command {
    Command::new("gen")
        .short_flag('g')
        .long_flag("generate")
        .about("Generate a maze.")
        .arg(
            Arg::new("algorithm")
                .short('a')
                .long("algorithm")
                .help("selects the algorithm to use: a classic name or a maze id from `list`")
                .display_order(0)
                .default_value("recursive-backtracker")
                .value_parser(algorithms())
                .action(ArgAction::Set),
        )
        .arg(number_arg(
            "seed",
            's',
            "selects the seed to use",
            1,
            value_parser!(u64),
        ))
        .arg(number_arg(
            "width",
            'W',
            "selects the width of the maze",
            2,
            value_parser!(usize),
        ))
        .arg(number_arg(
            "height",
            'H',
            "selects the height of the maze",
            3,
            value_parser!(usize),
        ))
        .arg(
            Arg::new("style")
                .long("style")
                .help("selects the style to use")
                .display_order(4)
                .value_parser(value_parser!(RenderStyle))
                .default_value("heavy")
                .action(ArgAction::Set),
        )
}

/// The classic square maze generators, kept under their old names.
const SQUARE: [&str; 10] = [
    "recursive-backtracker",
    "growing-tree",
    "growing-tree-mixed",
    "kruskal",
    "eller",
    "wilson",
    "hunt-and-kill",
    "sidewinder",
    "binary-tree",
    "prim",
];

/// The classic hexagonal maze generators, kept under their old names.
#[cfg(feature = "generators-hex")]
const HEX: [&str; 3] = [
    "hex-recursive-backtracker",
    "hex-growing-tree",
    "hex-aldous-broder",
];

/// Returns every algorithm `gen` accepts: the classic names, then the registered mazes.
pub fn algorithms() -> Vec<&'static str> {
    #[cfg(feature = "generators-hex")]
    let classic = [&SQUARE[..], &HEX[..]].concat();
    #[cfg(not(feature = "generators-hex"))]
    let classic = SQUARE;

    catalogue::choices(&classic, Category::Maze)
}

/// Returns an optional numeric argument with a short and a long flag.
fn number_arg(
    id: &'static str,
    short: char,
    help: &'static str,
    order: usize,
    parser: impl Into<ValueParser>,
) -> Arg {
    Arg::new(id)
        .short(short)
        .long(id)
        .help(help)
        .display_order(order)
        .value_parser(parser.into())
        .action(ArgAction::Set)
}

/// Runs the `gen` subcommand with its parsed arguments.
pub fn run(args: &ArgMatches) {
    let seed = *args.get_one::<u64>("seed").unwrap_or(&0);
    let width = *args.get_one::<usize>("width").unwrap_or(&8);
    let height = *args.get_one::<usize>("height").unwrap_or(&8);
    let algorithm = args.get_one::<String>("algorithm").expect("defaulted");
    let style = args.get_one::<RenderStyle>("style").expect("defaulted");

    // Classic names shadow registry ids of the same name, which draw the same maze for a
    // nonzero seed, so that seed 0 stays random and the hex variants keep their output.
    if let Some(grid) = square_maze(algorithm, seed, width, height) {
        render_grid(&grid, *style);
        return;
    }

    #[cfg(feature = "generators-hex")]
    if let Some(grid) = hex_maze(algorithm, seed, width, height) {
        render_hex_grid(&grid);
        return;
    }

    let seed = catalogue::seed_or_random(seed);
    match catalogue::generate(algorithm, seed, width, height) {
        Map::Maze(grid) => render_grid(&Wall4Grid::from(&grid), *style),
        _ => catalogue::fail(&format!("{algorithm} does not draw a square maze")),
    }
}

/// Generates a square maze with the classic generator named `algorithm`, or returns
/// `None` when no classic square generator has that name.
fn square_maze(algorithm: &str, seed: u64, width: usize, height: usize) -> Option<Wall4Grid> {
    let grid = match algorithm {
        "recursive-backtracker" => {
            RecursiveBacktracker4::new_from_seed(seed).generate(width, height)
        }
        "growing-tree" => {
            <GrowingTree4 as MazeGenerator2D>::new_from_seed(seed).generate(width, height)
        }
        "growing-tree-mixed" => GrowingTree4::new_from_seed_with_selector(
            seed,
            MixedCell {
                newest_probability: 0.7,
            },
        )
        .generate(width, height),
        "kruskal" => <Kruskal4 as MazeGenerator2D>::new_from_seed(seed).generate(width, height),
        "eller" => <Eller4 as MazeGenerator2D>::new_from_seed(seed).generate(width, height),
        "wilson" => <Wilson4 as MazeGenerator2D>::new_from_seed(seed).generate(width, height),
        "hunt-and-kill" => {
            <HuntAndKill4 as MazeGenerator2D>::new_from_seed(seed).generate(width, height)
        }
        "sidewinder" => {
            <Sidewinder4 as MazeGenerator2D>::new_from_seed(seed).generate(width, height)
        }
        "binary-tree" => {
            <BinaryTree4 as MazeGenerator2D>::new_from_seed(seed).generate(width, height)
        }
        "prim" => <Prim4 as MazeGenerator2D>::new_from_seed(seed).generate(width, height),
        _ => return None,
    };

    Some(grid)
}

/// Generates a hexagonal maze with the classic generator named `algorithm`, or returns
/// `None` when no classic hexagonal generator has that name.
#[cfg(feature = "generators-hex")]
fn hex_maze(algorithm: &str, seed: u64, width: usize, height: usize) -> Option<Wall6Grid> {
    let grid = match algorithm {
        "hex-recursive-backtracker" => {
            RecursiveBacktracker6::new_from_seed(seed).generate(width, height)
        }
        "hex-growing-tree" => {
            <GrowingTree6 as MazeGenerator6D>::new_from_seed(seed).generate(width, height)
        }
        "hex-aldous-broder" => AldousBroder6::new_from_seed(seed).generate(width, height),
        _ => return None,
    };

    Some(grid)
}

/// Prints a square maze in `style`.
fn render_grid(grid: &Wall4Grid, style: RenderStyle) {
    match style {
        RenderStyle::Unicode(style) => {
            let renderer = UnicodeRenderer::new(style, true);
            println!("{}", renderer.render(grid).trim_end());
        }
        RenderStyle::Image(style) => {
            let renderer = ImageRenderer::new(style);
            println!("{}", renderer.render(grid).trim_end());
        }
    }
}

/// Prints a hexagonal maze as one hexadecimal wall mask per cell, odd rows indented.
#[cfg(feature = "generators-hex")]
fn render_hex_grid(grid: &Wall6Grid) {
    use std::fmt::Write;

    let index = |i: usize| isize::try_from(i).expect("grid sizes fit in isize");
    let mut output = String::new();
    for r in 0..grid.height() {
        if r % 2 == 1 {
            output.push(' ');
        }

        for q in 0..grid.width() {
            let walls = grid
                .get(HexCoord::new(index(q), index(r)))
                .expect("coord in bounds");
            write!(output, "{:02X} ", { **walls }).expect("writing to a String cannot fail");
        }

        output.push('\n');
    }

    println!("{}", output.trim_end());
}
