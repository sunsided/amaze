//! The application state: the chosen generator, its settings, and everything shown on
//! the canvas.

use amaze::city::CityGrid;
use amaze::dungeon::{DungeonGrid, DungeonType};
use amaze::generators::GenerationStep;
#[cfg(feature = "generators-hex")]
use amaze::generators::HexGenerationStep;
use amaze::preamble::*;
use amaze::registry::{self, Category, Generator, Param, Settings};
use eframe::egui;
use std::sync::Mutex;

/// Which kind of map the canvas shows, set by the last generation.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(crate) enum Mode {
    /// A square or hexagonal maze of cells and walls.
    Maze,
    /// A tile dungeon or cave.
    Dungeon,
    /// A city of roads and buildings.
    City,
}

/// The fixed-function maze algorithms of the classic generator API, used for the
/// mazes the registry does not offer and for animating the generation.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(crate) enum AlgorithmChoice {
    /// Depth-first search with backtracking.
    RecursiveBacktracker,
    /// Growing tree, mixing newest and random cell selection.
    GrowingTree,
    /// Randomised Kruskal.
    Kruskal,
    /// Eller's row-by-row algorithm.
    Eller,
    /// Wilson's loop-erased random walks.
    Wilson,
    /// Hunt and kill.
    HuntAndKill,
    /// Sidewinder.
    Sidewinder,
    /// Binary tree.
    BinaryTree,
    /// Randomised Prim.
    Prim,
    /// Recursive backtracker on a hexagonal grid.
    #[cfg(feature = "generators-hex")]
    RecursiveBacktracker6,
    /// Growing tree on a hexagonal grid.
    #[cfg(feature = "generators-hex")]
    GrowingTree6,
    /// Aldous-Broder on a hexagonal grid.
    #[cfg(feature = "generators-hex")]
    AldousBroder6,
}

impl AlgorithmChoice {
    /// Returns the name shown in the browser.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::RecursiveBacktracker => "Recursive backtracker",
            Self::GrowingTree => "Growing tree",
            Self::Kruskal => "Kruskal",
            Self::Eller => "Eller",
            Self::Wilson => "Wilson",
            Self::HuntAndKill => "Hunt and kill",
            Self::Sidewinder => "Sidewinder",
            Self::BinaryTree => "Binary tree",
            Self::Prim => "Prim",
            #[cfg(feature = "generators-hex")]
            Self::RecursiveBacktracker6 => "Hex recursive backtracker",
            #[cfg(feature = "generators-hex")]
            Self::GrowingTree6 => "Hex growing tree",
            #[cfg(feature = "generators-hex")]
            Self::AldousBroder6 => "Hex Aldous-Broder",
        }
    }

    /// Returns one sentence on how the algorithm works and how its mazes look.
    const fn description(self) -> &'static str {
        match self {
            Self::GrowingTree => {
                "Grows the maze from a list of cells, mostly the newest one: long corridors with some branching."
            }
            Self::Eller => {
                "Builds the maze one row at a time, joining sets of cells: runs in constant memory per row."
            }
            Self::Sidewinder => {
                "Carves eastward runs and joins each run north once: a clear bias towards the top row."
            }
            Self::BinaryTree => {
                "Opens north or east in every cell: the simplest maze, with two open borders and a diagonal grain."
            }
            #[cfg(feature = "generators-hex")]
            Self::RecursiveBacktracker6 | Self::GrowingTree6 | Self::AldousBroder6 => {
                "The same algorithm on hexagonal cells, with six walls each."
            }
            _ => "A classic spanning-tree maze.",
        }
    }

    /// Returns whether the maze is on a hexagonal grid.
    #[cfg(feature = "generators-hex")]
    pub(crate) const fn is_hex(self) -> bool {
        matches!(
            self,
            Self::RecursiveBacktracker6 | Self::GrowingTree6 | Self::AldousBroder6
        )
    }

    /// Returns the classic algorithm that animates the registry generator `id`, if any.
    fn animating(id: &str) -> Option<Self> {
        Some(match id {
            "recursive-backtracker" => Self::RecursiveBacktracker,
            "kruskal" => Self::Kruskal,
            "wilson" => Self::Wilson,
            "hunt-and-kill" => Self::HuntAndKill,
            "prim" => Self::Prim,
            _ => return None,
        })
    }
}

/// A generator the browser offers: one from the registry, or a classic one the registry
/// does not have.
#[derive(Debug, Copy, Clone)]
pub(crate) enum Choice {
    /// A registered generator, with its parameter schema.
    Registry(&'static Generator),
    /// A classic maze algorithm without parameters.
    Maze(AlgorithmChoice),
    /// A classic random-walk or chamber dungeon without parameters.
    Dungeon(DungeonType),
}

impl PartialEq for Choice {
    fn eq(&self, other: &Self) -> bool {
        self.name() == other.name()
    }
}

impl Choice {
    /// Returns every generator in browser order: the registry's, then the classic ones.
    pub(crate) fn all() -> Vec<Self> {
        let classic_mazes = [
            AlgorithmChoice::GrowingTree,
            AlgorithmChoice::Eller,
            AlgorithmChoice::Sidewinder,
            AlgorithmChoice::BinaryTree,
            #[cfg(feature = "generators-hex")]
            AlgorithmChoice::RecursiveBacktracker6,
            #[cfg(feature = "generators-hex")]
            AlgorithmChoice::GrowingTree6,
            #[cfg(feature = "generators-hex")]
            AlgorithmChoice::AldousBroder6,
        ];
        let classic_dungeons = [
            DungeonType::Rooms,
            DungeonType::Winding,
            DungeonType::Caverns,
            DungeonType::Chambers,
        ];

        registry::all()
            .iter()
            .map(Self::Registry)
            .chain(classic_mazes.into_iter().map(Self::Maze))
            .chain(classic_dungeons.into_iter().map(Self::Dungeon))
            .collect()
    }

    /// Returns the name shown to people.
    pub(crate) const fn name(&self) -> &'static str {
        match self {
            Self::Registry(generator) => generator.name,
            Self::Maze(algorithm) => algorithm.as_str(),
            Self::Dungeon(DungeonType::Rooms) => "Walker rooms",
            Self::Dungeon(DungeonType::Winding) => "Winding walker",
            Self::Dungeon(DungeonType::Caverns) => "Walker caverns",
            Self::Dungeon(DungeonType::Chambers) => "Chambers",
        }
    }

    /// Returns the id used in links: the registry id, or the name in kebab case for the
    /// classic generators.
    pub(crate) fn id(&self) -> String {
        match self {
            Self::Registry(generator) => generator.id.to_owned(),
            _ => self
                .name()
                .to_lowercase()
                .replace(|c: char| !c.is_ascii_alphanumeric(), "-"),
        }
    }

    /// Returns one sentence on what the generator does.
    pub(crate) const fn description(&self) -> &'static str {
        match self {
            Self::Registry(generator) => generator.description,
            Self::Maze(algorithm) => algorithm.description(),
            Self::Dungeon(DungeonType::Chambers) => {
                "Rectangular rooms joined by corridors along a room graph."
            }
            Self::Dungeon(_) => {
                "A digger walks the map and carves floor until enough tiles are open."
            }
        }
    }

    /// Returns the browser group.
    pub(crate) const fn category(&self) -> Category {
        match self {
            Self::Registry(generator) => generator.category,
            Self::Maze(_) => Category::Maze,
            Self::Dungeon(_) => Category::Dungeon,
        }
    }

    /// Returns the parameters besides seed and size.
    pub(crate) const fn params(&self) -> &'static [Param] {
        match self {
            Self::Registry(generator) => generator.params,
            _ => &[],
        }
    }

    /// Returns the settings a fresh selection starts with, keeping `seed`.
    pub(crate) fn default_settings(&self, seed: u64) -> Settings {
        let mut settings = match self {
            Self::Registry(generator) => generator.default_settings(),
            Self::Maze(_) => Settings {
                seed,
                width: 30,
                height: 20,
                values: Vec::new(),
            },
            Self::Dungeon(_) => Settings {
                seed,
                width: 80,
                height: 60,
                values: Vec::new(),
            },
        };
        settings.seed = seed;

        settings
    }

    /// Returns the classic algorithm that animates this generator's carving, if any.
    pub(crate) fn animation(&self) -> Option<AlgorithmChoice> {
        match self {
            Self::Registry(generator) => AlgorithmChoice::animating(generator.id),
            Self::Maze(algorithm) => Some(*algorithm),
            Self::Dungeon(_) => None,
        }
    }

    /// Returns whether this generator draws hexagonal mazes.
    #[cfg(feature = "generators-hex")]
    pub(crate) const fn is_hex(&self) -> bool {
        matches!(self, Self::Maze(algorithm) if algorithm.is_hex())
    }
}

/// Delay between the last parameter change and the regeneration, in seconds.
pub(crate) const DEBOUNCE: f64 = 0.15;

/// Everything the app shows and edits.
pub(crate) struct MyApp {
    /// The selected generator.
    pub(crate) choice: Choice,
    /// Its seed, size and parameter values.
    pub(crate) settings: Settings,
    /// The seed as typed, which may not parse yet.
    pub(crate) seed_input: String,
    /// The browser's search text.
    pub(crate) search: String,
    /// When to regenerate after a change, in egui seconds; `None` when up to date.
    pub(crate) regenerate_at: Option<f64>,
    /// The kind of map on the canvas.
    pub(crate) mode: Mode,
    /// The square maze on the canvas, as walls.
    pub(crate) maze: Mutex<Wall4Grid>,
    /// The hexagonal maze on the canvas, if a hex generator ran last.
    #[cfg(feature = "generators-hex")]
    pub(crate) hex_maze: Mutex<Option<Wall6Grid>>,
    /// The dungeon on the canvas.
    pub(crate) dungeon: Mutex<DungeonGrid>,
    /// The city on the canvas.
    pub(crate) city: CityGrid,
    /// Screen area of the canvas in the last frame; panning and zooming only act there.
    pub(crate) canvas: egui::Rect,
    /// Canvas scale; 1 draws a cell 30 points wide.
    pub(crate) zoom: f32,
    /// Canvas offset from centred, in points.
    pub(crate) pan: egui::Vec2,
    /// Whether the middle button is dragging the canvas.
    pub(crate) dragging: bool,
    /// The pointer position of the previous drag frame.
    pub(crate) last_cursor_pos: egui::Pos2,
    /// The canvas size of the previous frame, to keep the map centred on resize.
    pub(crate) prev_available_size: Option<egui::Vec2>,
    /// The picked start cell or tile.
    pub(crate) start_cell: Option<GridCoord2D>,
    /// The picked goal cell or tile.
    pub(crate) end_cell: Option<GridCoord2D>,
    /// The picked start cell of a hex maze.
    #[cfg(feature = "generators-hex")]
    pub(crate) hex_start_cell: Option<HexCoord>,
    /// The picked goal cell of a hex maze.
    #[cfg(feature = "generators-hex")]
    pub(crate) hex_end_cell: Option<HexCoord>,
    /// Recorded steps of the square maze animation.
    pub(crate) animation_steps: Vec<GenerationStep>,
    /// Recorded steps of the hex maze animation.
    #[cfg(feature = "generators-hex")]
    pub(crate) hex_animation_steps: Vec<HexGenerationStep>,
    /// The next step to replay.
    pub(crate) animation_index: usize,
    /// Whether the animation is playing.
    pub(crate) is_animating: bool,
    /// Whether the next frame fits the map to the canvas.
    pub(crate) auto_fit_pending: bool,
    /// Whether the view is still as the last fit left it; such a view refits when the
    /// canvas changes size, and panning or zooming ends that.
    pub(crate) view_fitted: bool,
    /// The link last shown in the address bar, to update it only on change.
    pub(crate) link: String,
    /// Whether the browser scrolls the selected generator into view on its next frame,
    /// as after opening a link.
    pub(crate) reveal_choice: bool,
}

impl Default for MyApp {
    fn default() -> Self {
        let choice = Choice::all()[0];
        let seed = 1337;
        let mut app = Self {
            choice,
            settings: choice.default_settings(seed),
            seed_input: seed.to_string(),
            search: String::new(),
            regenerate_at: None,
            mode: Mode::Maze,
            maze: Mutex::new(Wall4Grid::new(1, 1)),
            #[cfg(feature = "generators-hex")]
            hex_maze: Mutex::new(None),
            dungeon: Mutex::new(DungeonGrid::new(1, 1)),
            city: CityGrid::new(1, 1),
            canvas: egui::Rect::NOTHING,
            zoom: 1.0,
            pan: egui::Vec2::ZERO,
            dragging: false,
            last_cursor_pos: egui::Pos2::ZERO,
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
            view_fitted: true,
            link: String::new(),
            reveal_choice: false,
        };
        crate::regenerate(&mut app);

        app
    }
}

impl MyApp {
    /// Opens the app on the map `link` describes, or on the default map when it names no
    /// known generator; applies the link's theme to `ctx`.
    pub(crate) fn from_link(ctx: &egui::Context, link: Option<&str>) -> Self {
        let mut app = Self::default();
        let Some(link) = link.and_then(|l| crate::link::decode(l, app.settings.seed)) else {
            return app;
        };

        if let Some(theme) = link.theme {
            ctx.set_theme(theme);
        }

        app.choice = link.choice;
        app.seed_input = link.settings.seed.to_string();
        app.settings = link.settings;
        app.reveal_choice = true;
        crate::regenerate(&mut app);

        app
    }
}
