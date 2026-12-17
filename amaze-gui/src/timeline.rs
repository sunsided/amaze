//! The generation timeline: the steps that built the current map, replayed onto a blank
//! map at any speed, with play, pause, single steps, scrubbing and looping.
//!
//! Maze steps open passages, dungeon steps place tiles, and maps whose generator reports
//! no steps are revealed tile by tile, outwards from the centre. The last position always
//! shows the generated map itself, so effects that report no steps, such as braiding, appear
//! at the end.

pub(crate) mod bar;

use std::collections::VecDeque;

use amaze::city::CityGrid;
use amaze::dungeon::{DungeonGenerationStep, DungeonGrid, TileType};
#[cfg(feature = "generators-hex")]
use amaze::generators::HexGenerationStep;
use amaze::generators::{CellStep, GenerationStep};
use amaze::preamble::{GetCoordinateBounds2D, GridCoord2D, HexCoord, Wall4Grid, Wall6Grid};
use amaze::registry::Map;

use crate::MyApp;
use crate::state::{Choice, Mode};

/// Most steps a timeline records; larger traces fall back to a reveal.
pub(crate) const STEP_BUDGET: usize = 4_000_000;

/// Steps per second at which a new timeline plays: the whole run in about eight seconds.
const DEFAULT_DURATION: f64 = 8.0;

/// How many recent steps leave a fading trail.
pub(crate) const TRAIL: usize = 48;

/// The recorded steps of one map.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Steps {
    /// Passages opened in a square maze; cells numbered row by row.
    Square(Vec<CellStep>),
    /// Passages opened in a hex maze; cells numbered `r * width + q`.
    #[cfg(feature = "generators-hex")]
    Hex(Vec<CellStep>),
    /// Tiles placed in a dungeon.
    Dungeon(Vec<DungeonGenerationStep>),
    /// Tiles of the finished map, by index, in the order they appear.
    Reveal(Vec<usize>),
}

impl Steps {
    /// Returns the number of steps.
    pub(crate) fn len(&self) -> usize {
        match self {
            Self::Square(steps) => steps.len(),
            #[cfg(feature = "generators-hex")]
            Self::Hex(steps) => steps.len(),
            Self::Dungeon(steps) => steps.len(),
            Self::Reveal(order) => order.len(),
        }
    }

    /// Returns a short word for how the steps were obtained.
    pub(crate) const fn kind(&self) -> &'static str {
        match self {
            Self::Reveal(_) => "Reveal",
            _ => "Steps",
        }
    }
}

/// The map a timeline ends on, restored when it reaches its last position.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Finished {
    /// A square maze.
    Square(Wall4Grid),
    /// A hex maze.
    #[cfg(feature = "generators-hex")]
    Hex(Wall6Grid),
    /// A dungeon or cave.
    Dungeon(DungeonGrid),
    /// A city.
    City(CityGrid),
}

impl Finished {
    /// Returns the width and height of the map.
    fn size(&self) -> (usize, usize) {
        match self {
            Self::Square(maze) => (maze.width(), maze.height()),
            #[cfg(feature = "generators-hex")]
            Self::Hex(maze) => (maze.width(), maze.height()),
            Self::Dungeon(dungeon) => (dungeon.width(), dungeon.height()),
            Self::City(city) => (city.width(), city.height()),
        }
    }
}

/// A replay of the steps that built the current map.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Timeline {
    /// The steps.
    steps: Steps,
    /// The finished map.
    finished: Finished,
    /// How many steps are applied to the map on the canvas.
    position: usize,
    /// Whether the replay advances on its own.
    pub(crate) playing: bool,
    /// Whether the replay starts over after the last step.
    pub(crate) looping: bool,
    /// Playback speed in steps per second.
    pub(crate) speed: f64,
    /// Steps owed to the next frame, below one.
    carry: f64,
    /// Whether each cell is on the frontier at the current position.
    frontier: Vec<bool>,
    /// The cell the generator worked on last.
    current: Option<usize>,
}

impl Timeline {
    /// Returns a playing timeline of `steps` that ends on `finished`.
    pub(crate) fn new(steps: Steps, finished: Finished) -> Self {
        let (width, height) = finished.size();
        #[expect(clippy::cast_precision_loss, reason = "step counts are far below 2^52")]
        let speed = (steps.len() as f64 / DEFAULT_DURATION).max(30.0);

        Self {
            steps,
            finished,
            position: 0,
            playing: true,
            looping: false,
            speed,
            carry: 0.0,
            frontier: vec![false; width * height],
            current: None,
        }
    }

    /// Returns the number of steps.
    pub(crate) fn len(&self) -> usize {
        self.steps.len()
    }

    /// Returns how many steps are applied.
    pub(crate) const fn position(&self) -> usize {
        self.position
    }

    /// Returns a short word for how the steps were obtained.
    pub(crate) const fn kind(&self) -> &'static str {
        self.steps.kind()
    }

    /// Returns the width of the map, to turn cell indices into columns and rows.
    pub(crate) fn width(&self) -> usize {
        self.finished.size().0
    }

    /// Returns the cell the generator worked on last, unless the replay is finished.
    pub(crate) fn current(&self) -> Option<usize> {
        self.current.filter(|_| self.position < self.len())
    }

    /// Returns the frontier cells at the current position.
    pub(crate) fn frontier(&self) -> impl Iterator<Item = usize> + '_ {
        let done = self.position >= self.len();
        self.frontier
            .iter()
            .enumerate()
            .filter(move |&(_, &on)| on && !done)
            .map(|(cell, _)| cell)
    }

    /// Returns the cells of the last [`TRAIL`] steps, newest first.
    pub(crate) fn trail(&self) -> Vec<usize> {
        if self.position >= self.len() {
            return Vec::new();
        }

        let from = self.position.saturating_sub(TRAIL);
        (from..self.position)
            .rev()
            .filter_map(|i| self.cell_of(i))
            .collect()
    }

    /// Advances the replay by `dt` seconds of playback; returns whether the map changed.
    pub(crate) fn tick(&mut self, app_map: &mut MapState<'_>, dt: f64) -> bool {
        if !self.playing {
            return false;
        }

        if self.position >= self.len() {
            if !self.looping {
                self.playing = false;
                return false;
            }

            self.seek(app_map, 0);
        }

        self.carry += self.speed * dt;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a non-negative step count of one frame"
        )]
        let due = self.carry.floor() as usize;
        self.carry -= self.carry.floor();
        if due == 0 {
            return false;
        }

        let target = (self.position + due).min(self.len());
        self.seek(app_map, target);

        true
    }

    /// Shows the map after `target` steps: replays forward from the current position, or
    /// from a blank map when going back.
    pub(crate) fn seek(&mut self, map: &mut MapState<'_>, target: usize) {
        let target = target.min(self.len());
        if target < self.position || self.position == 0 {
            self.reset(map);
        }

        while self.position < target {
            self.apply(map, self.position);
            self.position += 1;
        }

        if self.position == self.len() {
            self.restore(map);
        }
    }

    /// Clears the canvas map to its blank start and rewinds.
    fn reset(&mut self, map: &mut MapState<'_>) {
        let (width, height) = self.finished.size();
        match map {
            MapState::Square(maze) => **maze = Wall4Grid::new(width, height),
            #[cfg(feature = "generators-hex")]
            MapState::Hex(maze) => **maze = Some(Wall6Grid::new(width, height)),
            MapState::Dungeon(dungeon) => **dungeon = DungeonGrid::new(width, height),
            MapState::City(city) => **city = CityGrid::new(width, height),
        }

        self.position = 0;
        self.current = None;
        self.frontier.fill(false);
    }

    /// Puts the finished map on the canvas.
    fn restore(&self, map: &mut MapState<'_>) {
        match (map, &self.finished) {
            (MapState::Square(maze), Finished::Square(done)) => **maze = done.clone(),
            #[cfg(feature = "generators-hex")]
            (MapState::Hex(maze), Finished::Hex(done)) => **maze = Some(done.clone()),
            (MapState::Dungeon(dungeon), Finished::Dungeon(done)) => **dungeon = done.clone(),
            (MapState::City(city), Finished::City(done)) => **city = done.clone(),
            _ => {}
        }
    }

    /// Applies step `index` to the canvas map and the overlay state.
    fn apply(&mut self, map: &mut MapState<'_>, index: usize) {
        let width = self.width();
        let maze_step = match (&self.steps, map) {
            (Steps::Square(steps), MapState::Square(maze)) => {
                let at = |cell: usize| GridCoord2D::new(cell % width, cell / width);
                if let CellStep::Carve { from, to } = steps[index] {
                    maze.remove_wall_between(at(from), at(to));
                }

                Some(steps[index])
            }
            #[cfg(feature = "generators-hex")]
            (Steps::Hex(steps), MapState::Hex(maze)) => {
                if let (CellStep::Carve { from, to }, Some(maze)) = (steps[index], maze.as_mut()) {
                    maze.remove_wall_between(hex(from, width), hex(to, width));
                }

                Some(steps[index])
            }
            (Steps::Dungeon(steps), MapState::Dungeon(dungeon)) => {
                self.current = place(dungeon, &steps[index]).map(|c| c.y * width + c.x);
                None
            }
            (Steps::Reveal(order), map) => {
                let cell = order[index];
                self.current = Some(cell);
                reveal(
                    map,
                    &self.finished,
                    GridCoord2D::new(cell % width, cell / width),
                );
                None
            }
            _ => None,
        };

        if let Some(step) = maze_step {
            self.follow(step);
        }
    }

    /// Updates the current cell and the frontier from a maze step.
    fn follow(&mut self, step: CellStep) {
        match step {
            CellStep::Visit { cell } | CellStep::Backtrack { to: cell } => {
                self.current = Some(cell);
                if let Some(slot) = self.frontier.get_mut(cell) {
                    *slot = false;
                }
            }
            CellStep::Carve { to, .. } => self.current = Some(to),
            CellStep::AddToFrontier { cell } => {
                if let Some(slot) = self.frontier.get_mut(cell) {
                    *slot = true;
                }
            }
            CellStep::Complete => {}
        }
    }

    /// Returns the cell step `index` touched, for the trail.
    fn cell_of(&self, index: usize) -> Option<usize> {
        let width = self.width();
        match &self.steps {
            Steps::Square(steps) => carved(steps[index]),
            #[cfg(feature = "generators-hex")]
            Steps::Hex(steps) => carved(steps[index]),
            Steps::Dungeon(steps) => tile_of(&steps[index]).map(|c| c.y * width + c.x),
            Steps::Reveal(order) => Some(order[index]),
        }
    }
}

/// The map on the canvas that a timeline replays onto.
pub(crate) enum MapState<'a> {
    /// The square maze.
    Square(&'a mut Wall4Grid),
    /// The hex maze.
    #[cfg(feature = "generators-hex")]
    Hex(&'a mut Option<Wall6Grid>),
    /// The dungeon.
    Dungeon(&'a mut DungeonGrid),
    /// The city.
    City(&'a mut CityGrid),
}

/// Returns the cell a carving step opened into.
const fn carved(step: CellStep) -> Option<usize> {
    match step {
        CellStep::Carve { to, .. } => Some(to),
        _ => None,
    }
}

/// Returns the hex with index `cell` in a maze `width` cells wide.
#[cfg(feature = "generators-hex")]
fn hex(cell: usize, width: usize) -> HexCoord {
    let index = |n: usize| isize::try_from(n).expect("hex mazes are small");
    HexCoord::new(index(cell % width), index(cell / width))
}

/// Returns the tile a dungeon step changes, if it changes one tile.
const fn tile_of(step: &DungeonGenerationStep) -> Option<GridCoord2D> {
    match step {
        DungeonGenerationStep::PlaceFloor { coord }
        | DungeonGenerationStep::PlaceWall { coord }
        | DungeonGenerationStep::PlaceWater { coord }
        | DungeonGenerationStep::SetExit { coord }
        | DungeonGenerationStep::PlaceEntity { coord, .. } => Some(*coord),
        DungeonGenerationStep::StampRoom { center, .. } => Some(*center),
        DungeonGenerationStep::PlaceRoom { rect }
        | DungeonGenerationStep::PlaceCorridor { rect } => Some(rect.origin),
        DungeonGenerationStep::Complete => None,
    }
}

/// Applies a dungeon step to `dungeon`; returns the tile it centres on.
fn place(dungeon: &mut DungeonGrid, step: &DungeonGenerationStep) -> Option<GridCoord2D> {
    let fill = |dungeon: &mut DungeonGrid, x0: usize, y0: usize, x1: usize, y1: usize| {
        for y in y0..=y1 {
            for x in x0..=x1 {
                dungeon.set(GridCoord2D::new(x, y), TileType::Floor);
            }
        }
    };

    match step {
        DungeonGenerationStep::PlaceFloor { coord } => dungeon.set(*coord, TileType::Floor),
        DungeonGenerationStep::PlaceWall { coord } => dungeon.set(*coord, TileType::Wall),
        DungeonGenerationStep::PlaceWater { coord } => dungeon.set(*coord, TileType::Water),
        DungeonGenerationStep::SetExit { coord } => dungeon.set_exit(*coord),
        DungeonGenerationStep::StampRoom {
            center,
            half_width,
            half_height,
        } => fill(
            dungeon,
            center.x.saturating_sub(*half_width),
            center.y.saturating_sub(*half_height),
            center.x + half_width,
            center.y + half_height,
        ),
        DungeonGenerationStep::PlaceRoom { rect }
        | DungeonGenerationStep::PlaceCorridor { rect } => {
            fill(
                dungeon,
                rect.origin.x,
                rect.origin.y,
                rect.origin.x + rect.width - 1,
                rect.origin.y + rect.height - 1,
            );
        }
        DungeonGenerationStep::PlaceEntity { .. } | DungeonGenerationStep::Complete => {}
    }

    tile_of(step)
}

/// Copies the finished map's tile, or a maze cell's walls, at `coord` onto the canvas map.
fn reveal(map: &mut MapState<'_>, finished: &Finished, coord: GridCoord2D) {
    match (map, finished) {
        (MapState::Square(maze), Finished::Square(done)) => maze[coord] = done[coord],
        (MapState::Dungeon(dungeon), Finished::Dungeon(done)) => {
            if let Some(tile) = done.get(coord) {
                dungeon.set(coord, tile);
            }
        }
        (MapState::City(city), Finished::City(done)) => {
            if let Some(tile) = done.get(coord) {
                city.set(coord, tile);
            }
        }
        _ => {}
    }
}

/// Returns every cell of a `width × height` map in breadth-first order from the centre,
/// so a reveal spreads outwards like ink.
pub(crate) fn ripple(width: usize, height: usize) -> Vec<usize> {
    let mut seen = vec![false; width * height];
    let mut order = Vec::with_capacity(width * height);
    let mut queue = VecDeque::new();
    if width == 0 || height == 0 {
        return order;
    }

    let start = (height / 2) * width + width / 2;
    seen[start] = true;
    queue.push_back(start);
    while let Some(cell) = queue.pop_front() {
        order.push(cell);
        let (x, y) = (cell % width, cell / width);
        let neighbours = [
            (x > 0).then(|| cell - 1),
            (x + 1 < width).then(|| cell + 1),
            (y > 0).then(|| cell - width),
            (y + 1 < height).then(|| cell + width),
        ];
        for next in neighbours.into_iter().flatten() {
            if !seen[next] {
                seen[next] = true;
                queue.push_back(next);
            }
        }
    }

    order
}

/// Returns the classic square steps as cell steps, cells numbered row by row.
pub(crate) fn from_classic(steps: &[GenerationStep], width: usize) -> Vec<CellStep> {
    let id = |c: GridCoord2D| c.y * width + c.x;
    steps
        .iter()
        .map(|step| match *step {
            GenerationStep::Visit { cell } => CellStep::Visit { cell: id(cell) },
            GenerationStep::Carve { from, to } => CellStep::Carve {
                from: id(from),
                to: id(to),
            },
            GenerationStep::Backtrack { to } => CellStep::Backtrack { to: id(to) },
            GenerationStep::AddToFrontier { cell } => CellStep::AddToFrontier { cell: id(cell) },
            GenerationStep::Complete => CellStep::Complete,
        })
        .collect()
}

/// Returns the classic hex steps as cell steps, cells numbered `r * width + q`.
#[cfg(feature = "generators-hex")]
pub(crate) fn from_hex(steps: &[HexGenerationStep], width: usize) -> Vec<CellStep> {
    let id =
        |c: HexCoord| usize::try_from(c.r).unwrap_or(0) * width + usize::try_from(c.q).unwrap_or(0);
    steps
        .iter()
        .map(|step| match *step {
            HexGenerationStep::Visit { cell } => CellStep::Visit { cell: id(cell) },
            HexGenerationStep::Carve { from, to } => CellStep::Carve {
                from: id(from),
                to: id(to),
            },
            HexGenerationStep::Backtrack { to } => CellStep::Backtrack { to: id(to) },
            HexGenerationStep::AddToFrontier { cell } => CellStep::AddToFrontier { cell: id(cell) },
            HexGenerationStep::Complete => CellStep::Complete,
        })
        .collect()
}

/// Returns the steps and finished map of a registry map and its trace: recorded maze or
/// dungeon steps when there are any and they are complete, a reveal otherwise.
pub(crate) fn from_registry(map: &Map, trace: &amaze::registry::Trace) -> (Steps, Finished) {
    let complete = !trace.is_truncated();
    match map {
        Map::Maze(grid) => {
            let maze = Wall4Grid::from(grid);
            let steps = if complete && !trace.maze_steps().is_empty() {
                Steps::Square(trace.maze_steps().to_vec())
            } else {
                Steps::Reveal(ripple(maze.width(), maze.height()))
            };
            (steps, Finished::Square(maze))
        }
        Map::Dungeon(dungeon) => {
            let steps = if complete && !trace.dungeon_steps().is_empty() {
                Steps::Dungeon(trace.dungeon_steps().to_vec())
            } else {
                Steps::Reveal(ripple(dungeon.width(), dungeon.height()))
            };
            (steps, Finished::Dungeon(dungeon.clone()))
        }
        Map::City(city) => (
            Steps::Reveal(ripple(city.width(), city.height())),
            Finished::City(city.clone()),
        ),
    }
}

/// Returns the canvas map of `app` for the timeline to replay onto.
pub(crate) fn map_state(app: &mut MyApp) -> MapState<'_> {
    match app.mode {
        #[cfg(feature = "generators-hex")]
        Mode::Maze if app.choice.is_hex() => MapState::Hex(app.hex_maze.get_mut().unwrap()),
        Mode::Maze => MapState::Square(app.maze.get_mut().unwrap()),
        Mode::Dungeon => MapState::Dungeon(app.dungeon.get_mut().unwrap()),
        Mode::City => MapState::City(&mut app.city),
    }
}

/// Records the steps of the current map and starts replaying them from a blank map.
pub(crate) fn start(app: &mut MyApp) {
    // The steps follow the settings and the finished map the canvas: both must agree.
    crate::flush(app);
    let (steps, finished) = record(app);
    let mut timeline = Timeline::new(steps, finished);
    timeline.seek(&mut map_state(app), 0);
    app.timeline = Some(timeline);
    app.map_version += 1;
}

/// Returns the steps that build the current map, and the map they end on.
fn record(app: &MyApp) -> (Steps, Finished) {
    let settings = &app.settings;
    let (width, height) = (settings.width, settings.height);
    match app.choice {
        Choice::Registry(generator) => {
            let (map, trace) = generator.generate_traced(settings, STEP_BUDGET);
            from_registry(&map, &trace)
        }
        #[cfg(feature = "generators-hex")]
        Choice::HexMaze(algorithm) => {
            let steps = crate::generate_hex_steps(algorithm, settings.seed, width, height);
            let maze = app.hex_maze.lock().unwrap().clone();
            let maze = maze.unwrap_or_else(|| Wall6Grid::new(width, height));
            (Steps::Hex(from_hex(&steps, width)), Finished::Hex(maze))
        }
        Choice::Maze(algorithm) => {
            let steps = crate::generate_steps(algorithm, settings.seed, width, height);
            let maze = app.maze.lock().unwrap().clone();
            (
                Steps::Square(from_classic(&steps, width)),
                Finished::Square(maze),
            )
        }
        Choice::Dungeon(_) => {
            let dungeon = app.dungeon.lock().unwrap().clone();
            let order = ripple(dungeon.width(), dungeon.height());
            (Steps::Reveal(order), Finished::Dungeon(dungeon))
        }
    }
}

/// Advances the app's timeline by one frame of `dt` seconds.
pub(crate) fn tick(app: &mut MyApp, dt: f64) {
    let Some(mut timeline) = app.timeline.take() else {
        return;
    };

    if timeline.tick(&mut map_state(app), dt) {
        app.map_version += 1;
    }

    app.timeline = Some(timeline);
}

/// Shows the app's timeline at `position`.
pub(crate) fn seek(app: &mut MyApp, position: usize) {
    let Some(mut timeline) = app.timeline.take() else {
        return;
    };

    if position != timeline.position() {
        timeline.seek(&mut map_state(app), position);
        app.map_version += 1;
    }

    app.timeline = Some(timeline);
}

/// Ends the app's timeline and shows the finished map.
pub(crate) fn close(app: &mut MyApp) {
    if let Some(len) = app.timeline.as_ref().map(Timeline::len) {
        seek(app, len);
    }

    app.timeline = None;
}

/// Tests of the replay.
#[cfg(test)]
mod tests {
    use super::*;

    /// A maze whose trace ran out of budget is revealed cell by cell instead of replaying
    /// part of its carving, and the reveal ends on the finished maze.
    #[test]
    fn truncated_maze_traces_fall_back_to_a_reveal() {
        let registry = amaze::registry::find("recursive-backtracker").expect("registered");
        let (map, trace) = registry.generate_traced(&registry.default_settings(), 10);
        let (steps, finished) = from_registry(&map, &trace);
        let Finished::Square(done) = finished.clone() else {
            panic!("a square maze");
        };

        assert_eq!(steps.kind(), "Reveal");
        let mut maze = Wall4Grid::new(1, 1);
        let mut timeline = Timeline::new(steps, finished);
        let len = timeline.len();
        timeline.seek(&mut MapState::Square(&mut maze), len);
        assert_eq!(maze, done);
    }

    /// A ripple visits every cell once.
    #[test]
    fn ripple_covers_every_cell_once() {
        let mut order = ripple(7, 4);
        order.sort_unstable();

        assert_eq!(order, (0..28).collect::<Vec<_>>());
    }

    /// Seeking anywhere and then to the end shows the finished maze, and seeking back
    /// replays from blank.
    #[test]
    fn seeking_ends_on_the_finished_maze() {
        let registry = amaze::registry::find("recursive-backtracker").expect("registered");
        let (map, trace) = registry.generate_traced(&registry.default_settings(), STEP_BUDGET);
        let (steps, finished) = from_registry(&map, &trace);
        let Finished::Square(done) = finished.clone() else {
            panic!("a square maze");
        };

        let mut maze = Wall4Grid::new(1, 1);
        let mut timeline = Timeline::new(steps, finished);
        let len = timeline.len();
        timeline.seek(&mut MapState::Square(&mut maze), len / 2);
        let halfway = maze.clone();
        timeline.seek(&mut MapState::Square(&mut maze), len);
        assert_eq!(maze, done);

        timeline.seek(&mut MapState::Square(&mut maze), len / 2);
        assert_eq!(maze, halfway);
        assert_ne!(halfway, done);
    }

    /// Animating while a size change waits for its debounce replays the new map instead of
    /// mixing the new settings' steps with the old map.
    #[test]
    fn starting_with_a_pending_change_replays_the_new_map() {
        let mut app = MyApp {
            choice: Choice::Maze(crate::state::AlgorithmChoice::Eller),
            ..MyApp::default()
        };
        app.settings.width = 5;
        crate::regenerate(&mut app);
        app.settings.width = 6;
        crate::schedule(&mut app, 0.0);

        start(&mut app);

        assert_eq!(app.regenerate_at, None);
        assert_eq!(app.maze.lock().unwrap().width(), 6);
    }
}
