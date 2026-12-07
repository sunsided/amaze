//! Generating mazes and dungeons from the current settings, with animation steps.

use amaze::dungeon::{DungeonGrid, DungeonType, DungeonWalkGenerator, RoomCorridorGenerator};
#[cfg(feature = "generators-hex")]
use amaze::generators::{
    AldousBroder6, GrowingTree6, HexGenerationStep, MazeGenerator6D, RecursiveBacktracker6,
};
use amaze::generators::{
    BinaryTree4, Eller4, GenerationStep, GrowingTree4, HuntAndKill4, Kruskal4, MazeGenerator2D,
    Prim4, RecursiveBacktracker4, Sidewinder4, Wilson4,
};
use amaze::preamble::*;
use amaze::registry::{Map, Settings};

use crate::state::{AlgorithmChoice, Choice, DEBOUNCE, Mode, MyApp};

pub(crate) fn generate_maze(
    algorithm: AlgorithmChoice,
    seed: u64,
    width: usize,
    height: usize,
) -> Wall4Grid {
    match algorithm {
        AlgorithmChoice::RecursiveBacktracker => {
            RecursiveBacktracker4::new_from_seed(seed).generate(width, height)
        }
        AlgorithmChoice::GrowingTree => {
            <GrowingTree4 as MazeGenerator2D>::new_from_seed(seed).generate(width, height)
        }
        AlgorithmChoice::Kruskal => {
            <Kruskal4 as MazeGenerator2D>::new_from_seed(seed).generate(width, height)
        }
        AlgorithmChoice::Eller => {
            <Eller4 as MazeGenerator2D>::new_from_seed(seed).generate(width, height)
        }
        AlgorithmChoice::Wilson => {
            <Wilson4 as MazeGenerator2D>::new_from_seed(seed).generate(width, height)
        }
        AlgorithmChoice::HuntAndKill => {
            <HuntAndKill4 as MazeGenerator2D>::new_from_seed(seed).generate(width, height)
        }
        AlgorithmChoice::Sidewinder => {
            <Sidewinder4 as MazeGenerator2D>::new_from_seed(seed).generate(width, height)
        }
        AlgorithmChoice::BinaryTree => {
            <BinaryTree4 as MazeGenerator2D>::new_from_seed(seed).generate(width, height)
        }
        AlgorithmChoice::Prim => {
            <Prim4 as MazeGenerator2D>::new_from_seed(seed).generate(width, height)
        }
        #[cfg(feature = "generators-hex")]
        AlgorithmChoice::RecursiveBacktracker6
        | AlgorithmChoice::GrowingTree6
        | AlgorithmChoice::AldousBroder6 => Wall4Grid::new(width, height),
    }
}

pub(crate) fn generate_steps(
    algorithm: AlgorithmChoice,
    seed: u64,
    width: usize,
    height: usize,
) -> Vec<GenerationStep> {
    match algorithm {
        AlgorithmChoice::RecursiveBacktracker => RecursiveBacktracker4::new_from_seed(seed)
            .generate_steps(width, height)
            .collect(),
        AlgorithmChoice::GrowingTree => <GrowingTree4 as MazeGenerator2D>::new_from_seed(seed)
            .generate_steps(width, height)
            .collect(),
        AlgorithmChoice::Kruskal => <Kruskal4 as MazeGenerator2D>::new_from_seed(seed)
            .generate_steps(width, height)
            .collect(),
        AlgorithmChoice::Eller => <Eller4 as MazeGenerator2D>::new_from_seed(seed)
            .generate_steps(width, height)
            .collect(),
        AlgorithmChoice::Wilson => <Wilson4 as MazeGenerator2D>::new_from_seed(seed)
            .generate_steps(width, height)
            .collect(),
        AlgorithmChoice::HuntAndKill => <HuntAndKill4 as MazeGenerator2D>::new_from_seed(seed)
            .generate_steps(width, height)
            .collect(),
        AlgorithmChoice::Sidewinder => <Sidewinder4 as MazeGenerator2D>::new_from_seed(seed)
            .generate_steps(width, height)
            .collect(),
        AlgorithmChoice::BinaryTree => <BinaryTree4 as MazeGenerator2D>::new_from_seed(seed)
            .generate_steps(width, height)
            .collect(),
        AlgorithmChoice::Prim => <Prim4 as MazeGenerator2D>::new_from_seed(seed)
            .generate_steps(width, height)
            .collect(),
        #[cfg(feature = "generators-hex")]
        AlgorithmChoice::RecursiveBacktracker6
        | AlgorithmChoice::GrowingTree6
        | AlgorithmChoice::AldousBroder6 => {
            vec![GenerationStep::Complete]
        }
    }
}

#[cfg(feature = "generators-hex")]
pub(crate) fn generate_hex_steps(
    algorithm: AlgorithmChoice,
    seed: u64,
    width: usize,
    height: usize,
) -> Vec<HexGenerationStep> {
    match algorithm {
        AlgorithmChoice::RecursiveBacktracker6 => RecursiveBacktracker6::new_from_seed(seed)
            .generate_steps(width, height)
            .collect(),
        AlgorithmChoice::GrowingTree6 => <GrowingTree6 as MazeGenerator6D>::new_from_seed(seed)
            .generate_steps(width, height)
            .collect(),
        AlgorithmChoice::AldousBroder6 => AldousBroder6::new_from_seed(seed)
            .generate_steps(width, height)
            .collect(),
        _ => vec![HexGenerationStep::Complete],
    }
}

#[cfg(feature = "generators-hex")]
pub(crate) fn generate_hex_maze(
    algorithm: AlgorithmChoice,
    seed: u64,
    width: usize,
    height: usize,
) -> Wall6Grid {
    match algorithm {
        AlgorithmChoice::RecursiveBacktracker6 => {
            RecursiveBacktracker6::new_from_seed(seed).generate(width, height)
        }
        AlgorithmChoice::GrowingTree6 => {
            <GrowingTree6 as MazeGenerator6D>::new_from_seed(seed).generate(width, height)
        }
        AlgorithmChoice::AldousBroder6 => {
            AldousBroder6::new_from_seed(seed).generate(width, height)
        }
        _ => Wall6Grid::new(width, height),
    }
}

/// Regenerates the map from the current choice and settings, and stops the animation and
/// clears the picked cells, since both belong to the old map.
pub(crate) fn regenerate(app: &mut MyApp) {
    app.regenerate_at = None;
    app.is_animating = false;
    app.animation_steps.clear();
    #[cfg(feature = "generators-hex")]
    app.hex_animation_steps.clear();
    app.animation_index = 0;
    app.start_cell = None;
    app.end_cell = None;
    #[cfg(feature = "generators-hex")]
    {
        app.hex_start_cell = None;
        app.hex_end_cell = None;
    }
    app.auto_fit_pending = true;
    app.pan = egui::Vec2::ZERO;

    let Settings {
        seed,
        width,
        height,
        ..
    } = app.settings;
    match app.choice {
        Choice::Registry(generator) => show(app, generator.generate(&app.settings)),
        #[cfg(feature = "generators-hex")]
        Choice::Maze(algorithm) if algorithm.is_hex() => {
            *app.hex_maze.lock().unwrap() = Some(generate_hex_maze(algorithm, seed, width, height));
            app.mode = Mode::Maze;
        }
        Choice::Maze(algorithm) => {
            *app.maze.lock().unwrap() = generate_maze(algorithm, seed, width, height);
            app.mode = Mode::Maze;
        }
        Choice::Dungeon(kind) => {
            *app.dungeon.lock().unwrap() = generate_dungeon(kind, seed, width, height);
            app.mode = Mode::Dungeon;
        }
    }
}

/// Puts a registry map on the canvas.
fn show(app: &mut MyApp, map: Map) {
    match map {
        Map::Maze(grid) => {
            *app.maze.lock().unwrap() = Wall4Grid::from(&grid);
            app.mode = Mode::Maze;
        }
        Map::Dungeon(dungeon) => {
            *app.dungeon.lock().unwrap() = dungeon;
            app.mode = Mode::Dungeon;
        }
        Map::City(city) => {
            app.city = city;
            app.mode = Mode::City;
        }
    }
}

/// Generates a classic dungeon: chambers along a room graph, or a random walk that opens
/// a fifth of the map.
fn generate_dungeon(kind: DungeonType, seed: u64, width: usize, height: usize) -> DungeonGrid {
    if kind == DungeonType::Chambers {
        return RoomCorridorGenerator::new_from_seed(seed).generate(width, height);
    }

    DungeonWalkGenerator::new_from_seed(kind, seed)
        .with_winding_probability(50)
        .with_long_walk_range(7, 17)
        .generate(width, height, width * height / 5)
}

/// Switches to `choice` with its default settings, keeping the seed, and generates.
pub(crate) fn select(app: &mut MyApp, choice: Choice) {
    app.choice = choice;
    app.settings = choice.default_settings(app.settings.seed);
    regenerate(app);
}

/// Regenerates [`DEBOUNCE`] seconds after the last change, so dragging a slider does not
/// regenerate on every frame.
pub(crate) fn schedule(app: &mut MyApp, now: f64) {
    app.regenerate_at = Some(now + DEBOUNCE);
}

/// Regenerates when a scheduled regeneration is due.
pub(crate) fn regenerate_when_due(app: &mut MyApp, now: f64) {
    if app.regenerate_at.is_some_and(|at| now >= at) {
        regenerate(app);
    }
}
