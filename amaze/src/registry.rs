//! A catalogue of every generator with its parameters, so front ends can list
//! generators, draw a widget per parameter and store settings in a URL without
//! knowing any generator by name.
//!
//! # Examples
//!
//! ```
//! use amaze::registry::{self, Map};
//!
//! let bsp = registry::find("bsp-dungeon").expect("registered");
//! let mut settings = bsp.default_settings();
//! settings.seed = 7;
//! let map = bsp.generate(&settings);
//! assert!(matches!(map, Map::Dungeon(_)));
//!
//! let query = bsp.to_query(&settings);
//! assert_eq!(bsp.parse_query(&query), Ok(settings));
//! ```

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

mod entries;
mod query;
mod trace;

pub use query::QueryError;
pub use trace::Trace;

use crate::city::CityGrid;
use crate::dungeon::DungeonGrid;
use crate::topology::{PassageGrid, SquareTopology};

/// What kind of map a generator draws, which decides how it is rendered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    /// A perfect or braided maze of cells and passages.
    Maze,
    /// A tile dungeon or cave.
    Dungeon,
    /// A city of roads, lots and buildings.
    City,
}

/// The type and range of a parameter, which decides the widget that edits it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParamKind {
    /// A whole number in `min..=max`.
    Int {
        /// Smallest allowed value.
        min: i64,
        /// Largest allowed value.
        max: i64,
    },
    /// A real number in `min..=max`.
    Float {
        /// Smallest allowed value.
        min: f64,
        /// Largest allowed value.
        max: f64,
    },
    /// On or off.
    Bool,
    /// One of a fixed list of options, by index; the strings are their names.
    Choice(&'static [&'static str]),
}

/// The value of one parameter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value {
    /// The value of a [`ParamKind::Int`].
    Int(i64),
    /// The value of a [`ParamKind::Float`].
    Float(f64),
    /// The value of a [`ParamKind::Bool`].
    Bool(bool),
    /// The index of the chosen option of a [`ParamKind::Choice`].
    Choice(usize),
}

/// One parameter of a generator.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Param {
    /// Machine-readable id, unique within the generator and used as the URL key.
    pub id: &'static str,
    /// Name shown next to the widget, in sentence case.
    pub name: &'static str,
    /// The type and range.
    pub kind: ParamKind,
    /// The value a new [`Settings`] starts with; always valid for `kind`.
    pub default: Value,
}

impl Param {
    /// Returns `value` brought into this parameter's range, or the default when it has the
    /// wrong type.
    #[must_use]
    pub fn clamp(&self, value: Value) -> Value {
        match (self.kind, value) {
            (ParamKind::Int { min, max }, Value::Int(v)) => Value::Int(v.clamp(min, max)),
            (ParamKind::Float { min, max }, Value::Float(v)) if !v.is_nan() => {
                Value::Float(v.clamp(min, max))
            }
            (ParamKind::Bool, Value::Bool(v)) => Value::Bool(v),
            (ParamKind::Choice(options), Value::Choice(v)) if v < options.len() => Value::Choice(v),
            _ => self.default,
        }
    }
}

/// Everything a generator needs for one run.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// Seed of the random number generator.
    pub seed: u64,
    /// Map width in cells or tiles.
    pub width: usize,
    /// Map height in cells or tiles.
    pub height: usize,
    /// One value per [`Generator::params`] entry, in the same order.
    pub values: Vec<Value>,
}

/// A map drawn by a registered generator.
#[derive(Debug, Clone, PartialEq)]
pub enum Map {
    /// A maze on a square grid.
    Maze(PassageGrid<SquareTopology>),
    /// A tile dungeon or cave.
    Dungeon(DungeonGrid),
    /// A city.
    City(CityGrid),
}

/// A registered generator: what it is called, what it takes and how to run it.
#[derive(Debug, Clone, Copy)]
pub struct Generator {
    /// Machine-readable id in kebab case, unique in the registry; used by the CLI and URLs.
    pub id: &'static str,
    /// Name shown to people.
    pub name: &'static str,
    /// One sentence on what the generator does and how its maps look.
    pub description: &'static str,
    /// The kind of map it draws.
    pub category: Category,
    /// Width and height a new [`Settings`] starts with.
    pub default_size: (usize, usize),
    /// The parameters besides seed and size.
    pub params: &'static [Param],
    /// Runs the generator on settings whose values are already clamped, reporting its
    /// steps to the trace where the generator has any.
    build: fn(&Settings, &mut Trace) -> Map,
}

impl Generator {
    /// Returns settings with seed 0, the default size and every parameter at its default.
    #[must_use]
    pub fn default_settings(&self) -> Settings {
        Settings {
            seed: 0,
            width: self.default_size.0,
            height: self.default_size.1,
            values: self.params.iter().map(|p| p.default).collect(),
        }
    }

    /// Generates a map. Values that are missing, of the wrong type or out of range are
    /// replaced by their default or clamped, so any settings give a map.
    #[must_use]
    pub fn generate(&self, settings: &Settings) -> Map {
        self.run(settings, &mut Trace::off())
    }

    /// Generates a map like [`Generator::generate`] and records up to `budget` of the
    /// steps that led to it. Generators without steps, and post-processing such as
    /// braiding, leave nothing in the trace; replaying it then ends short of the map, which
    /// front ends close by showing the map itself.
    #[must_use]
    pub fn generate_traced(&self, settings: &Settings, budget: usize) -> (Map, Trace) {
        let mut trace = Trace::recording(budget);
        let map = self.run(settings, &mut trace);

        (map, trace)
    }

    /// Runs the generator on `settings` with its values clamped, reporting to `trace`.
    fn run(&self, settings: &Settings, trace: &mut Trace) -> Map {
        let values = self
            .params
            .iter()
            .enumerate()
            .map(|(i, p)| settings.values.get(i).map_or(p.default, |&v| p.clamp(v)))
            .collect();

        (self.build)(
            &Settings {
                values,
                ..settings.clone()
            },
            trace,
        )
    }
}

/// Returns every generator compiled in, mazes first, then dungeons, then cities.
#[must_use]
pub fn all() -> &'static [Generator] {
    entries::ALL
}

/// Returns the generator with `id`, or `None` when there is none.
#[must_use]
pub fn find(id: &str) -> Option<&'static Generator> {
    all().iter().find(|g| g.id == id)
}
