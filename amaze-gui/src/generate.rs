//! Generating mazes and dungeons from the current settings, with animation steps.

use amaze::dungeon::{DungeonType, DungeonWalkGenerator, RoomCorridorGenerator};
#[cfg(feature = "generators-hex")]
use amaze::generators::{
    AldousBroder6, GrowingTree6, HexGenerationStep, MazeGenerator6D, RecursiveBacktracker6,
};
use amaze::generators::{
    BinaryTree4, Eller4, GenerationStep, GrowingTree4, HuntAndKill4, Kruskal4, MazeGenerator2D,
    Prim4, RecursiveBacktracker4, Sidewinder4, Wilson4,
};
use amaze::preamble::*;

use crate::{AlgorithmChoice, MyApp};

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

pub(crate) fn regenerate_maze(app: &mut MyApp) {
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

    #[cfg(feature = "generators-hex")]
    if app.algorithm.is_hex() {
        let grid = generate_hex_maze(app.algorithm, app.seed, app.width, app.height);
        let mut lock = app.hex_maze.lock().unwrap();
        *lock = Some(grid);
        return;
    }

    let mut lock = app.maze.lock().unwrap();
    *lock = generate_maze(app.algorithm, app.seed, app.width, app.height);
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

pub(crate) fn regenerate_dungeon(app: &mut MyApp) {
    app.start_cell = None;
    app.end_cell = None;
    app.auto_fit_pending = true;
    let mut lock = app.dungeon.lock().unwrap();
    *lock = if app.dungeon_type == DungeonType::Chambers {
        RoomCorridorGenerator::new_from_seed(app.seed).generate(app.width, app.height)
    } else {
        DungeonWalkGenerator::new_from_seed(app.dungeon_type, app.seed)
            .with_winding_probability(app.winding_probability)
            .with_long_walk_range(app.long_walk_min, app.long_walk_max)
            .generate(app.width, app.height, app.floor_count)
    };
}
