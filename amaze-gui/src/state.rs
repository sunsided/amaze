//! The application state: the chosen generator, its settings, and everything shown on
//! the canvas.

use amaze::city::CityGrid;
use amaze::dungeon::{DungeonGrid, DungeonType};
use amaze::preamble::{GridCoord2D, HexCoord, Wall4Grid, Wall6Grid};
use amaze::registry::{self, Category, Generator, Param, Settings};
use eframe::egui;
use std::sync::Mutex;

use crate::camera::Camera;
use crate::command::Palette;
use crate::compare::Compare;
use crate::history::History;
use crate::map_theme::MapTheme;
use crate::render::{AnalysisCache, MapTexture, Overlays, RouteCache};
use crate::timeline::Timeline;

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

/// The fixed-function square maze algorithms of the classic generator API, for the mazes
/// the registry does not offer.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(crate) enum AlgorithmChoice {
    /// Growing tree, mixing newest and random cell selection.
    GrowingTree,
    /// Eller's row-by-row algorithm.
    Eller,
    /// Sidewinder.
    Sidewinder,
    /// Binary tree.
    BinaryTree,
}

impl AlgorithmChoice {
    /// Returns the name shown in the browser.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::GrowingTree => "Growing tree",
            Self::Eller => "Eller",
            Self::Sidewinder => "Sidewinder",
            Self::BinaryTree => "Binary tree",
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
        }
    }
}

/// The fixed-function hexagonal maze algorithms of the classic generator API.
#[cfg(feature = "generators-hex")]
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(crate) enum HexAlgorithm {
    /// Recursive backtracker on a hexagonal grid.
    RecursiveBacktracker,
    /// Growing tree on a hexagonal grid.
    GrowingTree,
    /// Aldous-Broder on a hexagonal grid.
    AldousBroder,
}

#[cfg(feature = "generators-hex")]
impl HexAlgorithm {
    /// Returns the name shown in the browser.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::RecursiveBacktracker => "Hex recursive backtracker",
            Self::GrowingTree => "Hex growing tree",
            Self::AldousBroder => "Hex Aldous-Broder",
        }
    }
}

/// A generator the browser offers: one from the registry, or a classic one the registry
/// does not have.
#[derive(Debug, Copy, Clone)]
pub(crate) enum Choice {
    /// A registered generator, with its parameter schema.
    Registry(&'static Generator),
    /// A classic square maze algorithm without parameters.
    Maze(AlgorithmChoice),
    /// A classic hexagonal maze algorithm without parameters.
    #[cfg(feature = "generators-hex")]
    HexMaze(HexAlgorithm),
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
            Self::Maze(AlgorithmChoice::GrowingTree),
            Self::Maze(AlgorithmChoice::Eller),
            Self::Maze(AlgorithmChoice::Sidewinder),
            Self::Maze(AlgorithmChoice::BinaryTree),
            #[cfg(feature = "generators-hex")]
            Self::HexMaze(HexAlgorithm::RecursiveBacktracker),
            #[cfg(feature = "generators-hex")]
            Self::HexMaze(HexAlgorithm::GrowingTree),
            #[cfg(feature = "generators-hex")]
            Self::HexMaze(HexAlgorithm::AldousBroder),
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
            .chain(classic_mazes)
            .chain(classic_dungeons.into_iter().map(Self::Dungeon))
            .collect()
    }

    /// Returns the name shown to people.
    pub(crate) const fn name(&self) -> &'static str {
        match self {
            Self::Registry(generator) => generator.name,
            Self::Maze(algorithm) => algorithm.as_str(),
            #[cfg(feature = "generators-hex")]
            Self::HexMaze(algorithm) => algorithm.as_str(),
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
            #[cfg(feature = "generators-hex")]
            Self::HexMaze(_) => "The same algorithm on hexagonal cells, with six walls each.",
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
            #[cfg(feature = "generators-hex")]
            Self::HexMaze(_) => Category::Maze,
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
            #[cfg(feature = "generators-hex")]
            Self::HexMaze(_) => Settings {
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

    /// Returns whether this generator draws hexagonal mazes.
    #[cfg(feature = "generators-hex")]
    pub(crate) const fn is_hex(&self) -> bool {
        matches!(self, Self::HexMaze(_))
    }
}

/// Delay between the last parameter change and the regeneration, in seconds.
pub(crate) const DEBOUNCE: f64 = 0.15;

/// A side panel shown as a sheet over the canvas on a narrow screen.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(crate) enum Sheet {
    /// The generator browser.
    Browser,
    /// The inspector.
    Inspector,
}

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
    /// Where the canvas looks and how close.
    pub(crate) camera: Camera,
    /// Counts changes to the map, so cached textures and routes know when they are stale.
    pub(crate) map_version: u64,
    /// The current map drawn into a texture.
    pub(crate) texture: MapTexture,
    /// The route between the picked cells.
    pub(crate) route: RouteCache,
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
    /// The replay of the steps that built the map, while one is open.
    pub(crate) timeline: Option<Timeline>,
    /// A line on the last export and the time, in seconds of input time, it hides.
    pub(crate) notice: Option<(String, f64)>,
    /// The colours the canvas draws maps in.
    pub(crate) map_theme: MapTheme,
    /// The compare view's panes and camera.
    pub(crate) compare: Compare,
    /// The command palette and shortcut sheet.
    pub(crate) palette: Palette,
    /// Earlier generators and settings, for undo and redo.
    pub(crate) history: History,
    /// Which analysis overlays are on.
    pub(crate) overlays: Overlays,
    /// The analysis the overlays show, cached per map.
    pub(crate) analysis: AnalysisCache,
    /// The link last shown in the address bar, to update it only on change.
    pub(crate) link: String,
    /// The side panel open as a sheet on a narrow screen, if any; wide screens show both.
    pub(crate) sheet: Option<Sheet>,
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
            camera: Camera::default(),
            map_version: 0,
            texture: MapTexture::default(),
            route: RouteCache::default(),
            start_cell: None,
            end_cell: None,
            #[cfg(feature = "generators-hex")]
            hex_start_cell: None,
            #[cfg(feature = "generators-hex")]
            hex_end_cell: None,
            timeline: None,
            notice: None,
            map_theme: MapTheme::default(),
            compare: Compare::default(),
            palette: Palette::default(),
            history: History::default(),
            overlays: Overlays::default(),
            analysis: AnalysisCache::default(),
            link: String::new(),
            reveal_choice: false,
            sheet: None,
        };
        crate::regenerate(&mut app);

        app
    }
}

impl MyApp {
    /// Returns the key of the map textures: the map version and the map theme, so a theme
    /// change redraws the textures without discarding the analysis and route, which only
    /// depend on the map.
    pub(crate) fn texture_key(&self) -> u64 {
        let theme = crate::map_theme::MapTheme::ALL
            .iter()
            .position(|&t| t == self.map_theme)
            .unwrap_or(0);

        self.map_version.wrapping_mul(8) + theme as u64
    }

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

        app.map_theme = link.look.unwrap_or_default();
        app.choice = link.choice;
        app.seed_input = link.settings.seed.to_string();
        app.settings = link.settings;
        app.reveal_choice = true;
        // The default map drawn above was never the user's: undo must not lead back to it.
        app.history = History::default();
        crate::regenerate(&mut app);

        app
    }
}

/// Tests of opening the app.
#[cfg(test)]
mod tests {
    use super::*;

    /// Opening a link starts a fresh history: undo does not jump to the default map.
    #[test]
    fn a_link_opens_without_undo() {
        let app = MyApp::from_link(&egui::Context::default(), Some("#g=bsp-dungeon&seed=9"));

        assert_eq!(app.settings.seed, 9);
        assert!(!app.history.can_undo());
    }
}
