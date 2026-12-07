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

/// Checks of the command line definition and the values it accepts.
#[cfg(test)]
mod tests {
    use super::cli;
    use amaze::registry::{self, Category};

    /// Returns whether `amaze-cli <command> <flag> <value>` parses.
    fn parses(command: &str, flag: &str, value: &str) -> bool {
        cli()
            .try_get_matches_from(["amaze-cli", command, flag, value])
            .is_ok()
    }

    /// The command line definition passes clap's own consistency checks.
    #[test]
    fn cli_is_consistent() {
        cli().debug_assert();
    }

    /// Every value accepted before the registry took over still parses.
    #[test]
    fn classic_values_parse() {
        let gen_names = [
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
            #[cfg(feature = "generators-hex")]
            "hex-recursive-backtracker",
            #[cfg(feature = "generators-hex")]
            "hex-growing-tree",
            #[cfg(feature = "generators-hex")]
            "hex-aldous-broder",
        ];
        let range_names = [
            "recursive-backtracker",
            "wilson",
            "kruskal",
            "prim",
            "true-prim",
            "hunt-and-kill",
            "aldous-broder",
        ];

        assert!(gen_names.iter().all(|name| parses("gen", "-a", name)));
        assert!(range_names.iter().all(|name| parses("range", "-a", name)));
        for kind in ["caverns", "rooms", "winding", "chambers"] {
            assert!(parses("gen-dungeon", "--type", kind), "{kind}");
        }
    }

    /// Every registered maze reaches gen and range, every dungeon gen-dungeon, and
    /// nothing reaches a command that cannot draw it.
    #[test]
    fn registered_ids_parse_by_category() {
        for generator in registry::all() {
            let maze = generator.category == Category::Maze;
            let dungeon = generator.category == Category::Dungeon;
            assert_eq!(parses("gen", "-a", generator.id), maze, "{}", generator.id);
            assert_eq!(
                parses("range", "-a", generator.id),
                maze,
                "{}",
                generator.id
            );
            assert_eq!(
                parses("gen-dungeon", "--type", generator.id),
                dungeon,
                "{}",
                generator.id
            );
        }
    }
}
