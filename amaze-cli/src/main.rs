//! `amaze-cli`: generates mazes, dungeons and benchmark maps from the command line.

#![warn(clippy::pedantic)]

mod catalogue;
mod dungeon;
mod maze;
mod range;

use clap::Command;

/// Parses the command line and runs the chosen subcommand.
fn main() {
    let matches = cli().get_matches();

    match matches.subcommand() {
        Some(("gen", args)) => maze::run(args),
        Some(("list", _)) => catalogue::print_generators(),
        Some(("movingai", args)) => catalogue::print_moving_ai(args),
        Some(("range", args)) => range::run(args),
        Some(("gen-dungeon", args)) => dungeon::run(args),
        _ => unreachable!(), // If all subcommands are defined above, anything else is unreachable
    }
}

/// Returns the command line definition with every subcommand.
fn cli() -> Command {
    Command::new("amaze-cli")
        .about("A Maze Generator")
        .version("0.2.0")
        .subcommand_required(true)
        .arg_required_else_help(true)
        .author("Markus Mayer")
        .subcommand(maze::command())
        .subcommand(dungeon::command())
        .subcommand(Command::new("list").about("List every generator with its parameters."))
        .subcommand(catalogue::moving_ai_command())
        .subcommand(range::command())
}

#[cfg(test)]
mod tests {
    use super::{cli, maze};

    /// The command line definition passes clap's own consistency checks.
    #[test]
    fn cli_is_consistent() {
        cli().debug_assert();
    }

    /// Every classic name and documented value still parses, beside new registry ids.
    #[test]
    fn classic_and_registered_values_parse() {
        let accepted = [
            ["gen", "-a", "growing-tree-mixed"],
            ["gen", "-a", "aldous-broder"],
            ["gen", "-a", "houston"],
            ["gen-dungeon", "--type", "chambers"],
            ["gen-dungeon", "--type", "caverns"],
            ["gen-dungeon", "--type", "bsp-dungeon"],
            ["range", "-a", "true-prim"],
            ["range", "-a", "houston"],
        ];
        for args in accepted {
            let argv = ["amaze-cli"].into_iter().chain(args);
            assert!(cli().try_get_matches_from(argv).is_ok(), "{args:?}");
        }

        for args in [
            ["gen", "-a", "bsp-dungeon"],
            ["gen-dungeon", "--type", "wilson"],
        ] {
            let argv = ["amaze-cli"].into_iter().chain(args);
            assert!(cli().try_get_matches_from(argv).is_err(), "{args:?}");
        }

        assert_eq!(maze::algorithms()[0], "recursive-backtracker");
    }
}
