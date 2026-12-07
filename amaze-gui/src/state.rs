//! The application state: mode, algorithm choice and everything shown on the canvas.

use amaze::dungeon::{DungeonGrid, DungeonType, DungeonWalkGenerator};
use amaze::generators::GenerationStep;
#[cfg(feature = "generators-hex")]
use amaze::generators::HexGenerationStep;
use amaze::preamble::*;
use eframe::egui;
use std::sync::Mutex;

use crate::generate::generate_maze;

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(crate) enum Mode {
    Maze,
    Dungeon,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(crate) enum AlgorithmChoice {
    RecursiveBacktracker,
    GrowingTree,
    Kruskal,
    Eller,
    Wilson,
    HuntAndKill,
    Sidewinder,
    BinaryTree,
    Prim,
    #[cfg(feature = "generators-hex")]
    RecursiveBacktracker6,
    #[cfg(feature = "generators-hex")]
    GrowingTree6,
    #[cfg(feature = "generators-hex")]
    AldousBroder6,
}

impl AlgorithmChoice {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::RecursiveBacktracker => "Recursive Backtracker",
            Self::GrowingTree => "Growing Tree",
            Self::Kruskal => "Kruskal",
            Self::Eller => "Eller",
            Self::Wilson => "Wilson",
            Self::HuntAndKill => "Hunt and Kill",
            Self::Sidewinder => "Sidewinder",
            Self::BinaryTree => "Binary Tree",
            Self::Prim => "Prim",
            #[cfg(feature = "generators-hex")]
            Self::RecursiveBacktracker6 => "Hex Recursive Backtracker",
            #[cfg(feature = "generators-hex")]
            Self::GrowingTree6 => "Hex Growing Tree",
            #[cfg(feature = "generators-hex")]
            Self::AldousBroder6 => "Hex Aldous-Broder",
        }
    }

    /// Returns whether the algorithm carves a hexagonal maze.
    #[cfg(feature = "generators-hex")]
    pub(crate) const fn is_hex(self) -> bool {
        match self {
            Self::RecursiveBacktracker6 | Self::GrowingTree6 | Self::AldousBroder6 => true,
            _ => false,
        }
    }
}

pub(crate) struct MyApp {
    pub(crate) mode: Mode,
    pub(crate) seed_input: String,
    pub(crate) seed: u64,
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) maze_width: usize,
    pub(crate) maze_height: usize,
    pub(crate) dungeon_width: usize,
    pub(crate) dungeon_height: usize,
    pub(crate) algorithm: AlgorithmChoice,
    pub(crate) maze: Mutex<Wall4Grid>,
    #[cfg(feature = "generators-hex")]
    pub(crate) hex_maze: Mutex<Option<Wall6Grid>>,
    pub(crate) dungeon: Mutex<DungeonGrid>,
    pub(crate) dungeon_type: DungeonType,
    pub(crate) floor_count: usize,
    pub(crate) winding_probability: u8,
    pub(crate) long_walk_min: usize,
    pub(crate) long_walk_max: usize,
    pub(crate) zoom: f32,
    pub(crate) pan: egui::Vec2,
    pub(crate) dragging: bool,
    pub(crate) last_cursor_pos: egui::Pos2,
    pub(crate) prev_available_size: Option<egui::Vec2>,
    pub(crate) start_cell: Option<GridCoord2D>,
    pub(crate) end_cell: Option<GridCoord2D>,
    #[cfg(feature = "generators-hex")]
    pub(crate) hex_start_cell: Option<HexCoord>,
    #[cfg(feature = "generators-hex")]
    pub(crate) hex_end_cell: Option<HexCoord>,
    pub(crate) animation_steps: Vec<GenerationStep>,
    #[cfg(feature = "generators-hex")]
    pub(crate) hex_animation_steps: Vec<HexGenerationStep>,
    pub(crate) animation_index: usize,
    pub(crate) is_animating: bool,
    pub(crate) auto_fit_pending: bool,
}

impl Default for MyApp {
    fn default() -> Self {
        let initial_seed = 1337;
        let maze_width = 30;
        let maze_height = 50;
        let dungeon_width = 100;
        let dungeon_height = 100;
        let initial_width = maze_width;
        let initial_height = maze_height;
        let algorithm = AlgorithmChoice::RecursiveBacktracker;
        let maze = generate_maze(algorithm, initial_seed, initial_width, initial_height);
        let dungeon = DungeonWalkGenerator::new_from_seed(DungeonType::Rooms, initial_seed)
            .with_winding_probability(50)
            .with_long_walk_range(7, 17)
            .generate(dungeon_width, dungeon_height, 220);

        Self {
            mode: Mode::Maze,
            seed_input: initial_seed.to_string(),
            seed: initial_seed,
            width: initial_width,
            height: initial_height,
            maze_width,
            maze_height,
            dungeon_width,
            dungeon_height,
            algorithm,
            maze: Mutex::new(maze),
            #[cfg(feature = "generators-hex")]
            hex_maze: Mutex::new(None),
            dungeon: Mutex::new(dungeon),
            dungeon_type: DungeonType::Rooms,
            floor_count: 220,
            winding_probability: 50,
            long_walk_min: 7,
            long_walk_max: 17,
            zoom: 1.0,
            pan: egui::Vec2::new(0.0, 0.0),
            dragging: false,
            last_cursor_pos: egui::Pos2::new(0.0, 0.0),
            prev_available_size: None,
            start_cell: None,
            end_cell: None,
            #[cfg(feature = "generators-hex")]
            hex_start_cell: None,
            #[cfg(feature = "generators-hex")]
            hex_end_cell: None,
            animation_steps: Vec::new(),
            #[cfg(feature = "generators-hex")]
            hex_animation_steps: Vec::new(),
            animation_index: 0,
            is_animating: false,
            auto_fit_pending: true,
        }
    }
}
