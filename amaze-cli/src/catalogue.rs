//! The `list` and `movingai` subcommands, which work on the generator registry.

use amaze::moving_ai::{MovingAiMap, Scenario};
use amaze::preamble::PassabilityGrid;
use amaze::registry::{self, Category, Map, ParamKind, Settings, Value};
use clap::builder::RangedU64ValueParser;
use clap::{Arg, Command, value_parser};

/// The most scenarios `movingai --scen` writes.
const MAX_SCENARIOS: u64 = 1_000_000;

/// Returns the definition of the `movingai` subcommand.
pub fn moving_ai_command() -> Command {
    Command::new("movingai")
        .about("Print a generated map in the Moving AI .map format, with optional scenarios.")
        .arg(
            Arg::new("generator")
                .help("generator id, as printed by `list`")
                .required(true)
                .value_parser(registry::all().iter().map(|g| g.id).collect::<Vec<_>>()),
        )
        .arg(
            Arg::new("seed")
                .short('s')
                .long("seed")
                .default_value("0")
                .value_parser(value_parser!(u64)),
        )
        .arg(
            Arg::new("width")
                .short('W')
                .long("width")
                .help("width in cells or tiles; the generator's default when left out")
                .value_parser(crate::side()),
        )
        .arg(
            Arg::new("height")
                .short('H')
                .long("height")
                .help("height in cells or tiles; the generator's default when left out")
                .value_parser(crate::side()),
        )
        .arg(
            Arg::new("scen")
                .long("scen")
                .help("also write this many random scenarios to <generator>.map.scen")
                .value_parser(RangedU64ValueParser::<usize>::new().range(1..=MAX_SCENARIOS)),
        )
        .arg(
            Arg::new("query")
                .short('q')
                .long("query")
                .help("generator parameters as a query, e.g. \"bias=0.8&braid=0.2\"; see `list`")
                .value_parser(value_parser!(String)),
        )
}

/// Prints every registered generator with its id, description and parameters.
pub fn print_generators() {
    for generator in registry::all() {
        println!(
            "{:<24} {:?}  {}",
            generator.id, generator.category, generator.name
        );
        println!("    {}", generator.description);
        for param in generator.params {
            let range = match param.kind {
                ParamKind::Int { min, max } => format!("{min}..={max}"),
                ParamKind::Float { min, max } => format!("{min}..={max}"),
                ParamKind::Bool => "0 or 1".to_owned(),
                ParamKind::Choice(options) => options.join(" | "),
            };
            let default = match param.default {
                Value::Int(v) => v.to_string(),
                Value::Float(v) => v.to_string(),
                Value::Bool(v) => u8::from(v).to_string(),
                Value::Choice(v) => v.to_string(),
            };
            println!("    {:<14} {range} (default {default})", param.id);
        }
    }
}

/// Generates a map with a registered generator and prints it as a Moving AI `.map`;
/// with `--scen N`, also writes N scenarios to `<generator>.map.scen`.
pub fn print_moving_ai(args: &clap::ArgMatches) {
    let id = args.get_one::<String>("generator").expect("required");
    let generator = registry::find(id).expect("validated by clap");
    let query = args.get_one::<String>("query").map_or("", String::as_str);
    let mut settings = generator.parse_query(query).unwrap_or_else(|error| {
        eprintln!("bad --query for {id}: {error}");
        std::process::exit(2);
    });
    settings.seed = *args.get_one::<u64>("seed").expect("defaulted");
    if let Some(&width) = args.get_one::<usize>("width") {
        settings.width = width;
    }

    if let Some(&height) = args.get_one::<usize>("height") {
        settings.height = height;
    }

    let map = match generator.generate(&settings) {
        Map::Maze(grid) => MovingAiMap::from(&PassabilityGrid::from(&grid)),
        Map::Dungeon(dungeon) => MovingAiMap::from(&dungeon),
        Map::City(city) => MovingAiMap::from(&city),
    };
    print!("{map}");

    if let Some(&count) = args.get_one::<usize>("scen") {
        let name = format!("{id}.map");
        let scenarios = map.scenarios(&name, count, settings.seed);
        let path = format!("{name}.scen");
        if let Err(error) = std::fs::write(&path, Scenario::write_all(&scenarios)) {
            eprintln!("Could not write {path}: {error}");
            std::process::exit(1);
        }

        eprintln!("Wrote {} scenarios to {path}", scenarios.len());
    }
}

/// Returns the values a subcommand accepts: its `classic` names, then the id of every
/// registered generator of `category` that is not among them.
pub fn choices(classic: &[&'static str], category: Category) -> Vec<&'static str> {
    let registered = registry::all()
        .iter()
        .filter(|g| g.category == category && !classic.contains(&g.id))
        .map(|g| g.id);

    classic.iter().copied().chain(registered).collect()
}

/// Returns `seed`, or a random seed for 0, so `gen` without `--seed` draws a new map each run.
pub fn seed_or_random(seed: u64) -> u64 {
    use std::hash::BuildHasher;

    if seed == 0 {
        std::collections::hash_map::RandomState::new().hash_one(0)
    } else {
        seed
    }
}

/// Generates a map with the registered generator `id`, every parameter at its default.
pub fn generate(id: &str, seed: u64, width: usize, height: usize) -> Map {
    let generator = registry::find(id).expect("validated by clap");

    generator.generate(&Settings {
        seed,
        width,
        height,
        ..generator.default_settings()
    })
}

/// Prints `message` as an error and exits with status 2, as for a bad argument.
pub fn fail(message: &str) -> ! {
    eprintln!("error: {message}");
    std::process::exit(2);
}

/// Checks of the registry helpers.
#[cfg(test)]
mod tests {
    use super::*;

    /// Classic names come first and registered ids are added once, only of the category.
    #[test]
    fn choices_add_each_registered_id_once() {
        let ids = choices(&["wilson", "classic"], Category::Maze);
        assert_eq!(ids[..2], ["wilson", "classic"]);
        assert_eq!(ids.iter().filter(|&&id| id == "wilson").count(), 1);
        assert!(ids.contains(&"houston"));
        assert!(!ids.contains(&"bsp-dungeon"));
    }
}
