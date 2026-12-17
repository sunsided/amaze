//! A playground for maze and procedural dungeon generation in Rust.
//!
//! `amaze` provides a collection of algorithms and utilities for creating,
//! solving, rendering, and serializing mazes and procedural dungeons.
//! It is the core library behind the `amaze-cli` and `amaze-gui` binaries,
//! suitable for games, simulations, and procedural-content experiments.
//!
//! # Features
//!
//! - **A generator registry**: [`registry::all`] lists ready-to-run maze, dungeon, cave and
//!   city generator with its name, description and parameter schema, and
//!   [`registry::Generator::generate`] runs any of them from [`registry::Settings`].
//! - **Maze generators on any topology** ([`topology::Topology`]): spanning-tree
//!   generators such as recursive backtracker, growing tree, Kruskal, Prim, Wilson and
//!   Aldous-Broder, divisions, origin shift and cellular automata, on square, hex,
//!   triangle, polar, Cairo, hyperbolic, Penrose and other grids, plus the classic
//!   4- and 6-connected types such as Eller, sidewinder and binary tree.
//! - **Procedural dungeons and caves**: rooms and mazes, BSP, room accretion,
//!   `TinyKeep`, cyclic lock-and-key dungeons, cellular caves and more, plus the classic
//!   caverns, rooms, winding and chambers layouts.
//! - **Cities**: block subdivision, light-cycle grids, grown road networks and walled
//!   towns on a [`city::CityGrid`].
//! - **Pathfinding solvers**: BFS, DFS, A\*, and dead-end filling,
//!   all implementing the shared [`preamble::MazeSolver`] trait.
//! - **Renderers**: Unicode box-drawing characters, PGM images and SVG drawings,
//!   plus statistics via [`preamble::MazeStats`].
//! - **Graph representations**: adjacency lists, edge lists, passability
//!   grids (with hex variants), and optional `petgraph` integration.
//! - **Serialization**: binary format, JSON, and file I/O support.
//!
//! # Quick Start
//!
//! Generate a small rectangular maze and render it with Unicode box-drawing
//! characters:
//!
//! ```
//! use amaze::generators::RecursiveBacktracker4;
//! use amaze::preamble::Wall4Grid;
//! use amaze::renderers::{UnicodeRenderStyle, UnicodeRenderer};
//!
//! let generator = RecursiveBacktracker4::new_from_seed(0xdeadbeef);
//! let grid: Wall4Grid = generator.generate(6, 6);
//!
//! let renderer = UnicodeRenderer::new(UnicodeRenderStyle::Heavy, true);
//! let output = renderer.render(&grid);
//! assert!(!output.is_empty());
//! ```
//!
//! # Feature Flags
//!
//! The crate ships with a rich set of optional features. The defaults are
//! `std`, `renderers`, `generators`, `solvers`, and `representations`.
//!
//! | Feature | Description |
//! |---------|-------------|
//! | `std` | The standard library: randomly seeded `new_random` and `Default`, file I/O, `petgraph` |
//! | `alloc` | Heap allocation; every module but [`fixed`] and the coordinate types needs it |
//! | `generators` | All 4-connected grid maze generation algorithms |
//! | `generators-hex` | All hexagonal (6-connected) maze generation algorithms |
//! | `solvers` | All maze solving algorithms (BFS, DFS, A\*, dead-end filling) |
//! | `renderers` | All rendering backends (Unicode, PGM and SVG) |
//! | `unicode-renderer` | Unicode box-drawing renderer |
//! | `pgm-renderer` | PGM image renderer |
//! | `svg-renderer` | SVG drawings of mazes on any topology and of tile maps |
//! | `representations` | Standard 4-connected graph representations |
//! | `hex-representations` | Hexagonal maze representations |
//! | `dungeon-representations` | Dungeon/cave representations |
//! | `binary-format` | Binary serialization format |
//! | `json-format` | JSON serialization format |
//! | `file-io` | File I/O combining binary and JSON formats |
//! | `petgraph` | `petgraph` integration for graph operations |
//! | `serde` | Serde serialization support |
//! | `moving-ai` | Moving AI `.map` and `.scen` benchmark export and import |
//! | `circuit` | Circuit-board trace networks routed with `connector-routing` |
//! | `routing` | Dungeon corridors routed together with `connector-routing` |
//! | `heuristic-search` | A\*, bidirectional and real-time (LRTA\*) search on any topology |
//! | `puzzles` | Number-path puzzles with unique solutions, via `constraint-search` |
//! | `crowds` | Collision-free crowds and traffic on dungeons and cities, via `mapf-search` |
//! | `evolve` | MAP-Elites over generator settings, via `evolutionary-planning` |
//! | `rrt` | Cave and road networks grown as RRT trees, via `sampling-planning` |
//!
//! Fine-grained sub-flags are documented in `Cargo.toml` and on docs.rs. Each
//! `generator-*` flag gates only one 4-connected convenience type (`generator-kruskal`
//! gates `Kruskal4`); the generic generators on any topology, such as `Kruskal`, the
//! registry and the other generator modules are always built. Each `solver-*` flag
//! gates one maze solver (`solver-bfs` gates `BfsSolver`). Any `solver-*`
//! flag on its own brings in the [`solvers`] module with [`preamble::MazeSolver`] and the
//! maze walkers.
//!
//! # `no_std` and embedded targets
//!
//! The crate is `no_std` unless `std` is on. With `default-features = false` and
//! `alloc`, everything but the OS-dependent parts above builds for bare-metal targets;
//! float math then goes through `libm`, so seeded float-heavy generators can differ
//! slightly from a `std` build. With neither, the [`fixed`] module carves and analyses
//! square mazes of up to 255 cells on caller-provided byte buffers, integer only, for
//! microcontrollers without an allocator.
//!
//! # Crate Layout
//!
//! The [`preamble`] module re-exports the most commonly used types.
//! Key modules: [`generators`], [`solvers`], [`renderers`],
//! [`dungeon`], [`representations`], and `storage` (with `file-io`).
//!
//! # Companion Crates
//!
//! - `amaze-cli` — command-line interface for generating and rendering mazes.
//! - `amaze-gui` — graphical user interface with live preview.
//!
//! # License
//!
//! Licensed under EUPL-1.2 OR MIT OR Apache-2.0.

#![cfg_attr(not(feature = "std"), no_std)]
#![forbid(unsafe_code)]

#[cfg(all(feature = "alloc", not(feature = "std")))]
#[macro_use]
extern crate alloc;
#[cfg(feature = "std")]
extern crate alloc;

/// The collections the crate uses: `hashbrown`'s hash maps, the same with and without
/// `std`, and `alloc`'s ordered ones and queues.
#[cfg(feature = "alloc")]
pub(crate) mod collections {
    pub use alloc::collections::{BTreeMap, BTreeSet, BinaryHeap, VecDeque};
    pub use hashbrown::hash_map;

    /// `hashbrown`'s map with its hasher and allocator pinned, as `std`'s has.
    pub type HashMap<K, V> = hashbrown::HashMap<K, V>;

    /// `hashbrown`'s set with its hasher and allocator pinned, as `std`'s has.
    pub type HashSet<T> = hashbrown::HashSet<T>;
}

/// What the standard prelude gives a `std` build and a `no_std` build lacks: the
/// `alloc` types and, through `libm`, the float methods.
#[cfg(feature = "alloc")]
pub(crate) mod prelude_alloc {
    pub use alloc::borrow::ToOwned;
    pub use alloc::string::{String, ToString};
    pub use alloc::vec::Vec;
    #[cfg(not(feature = "std"))]
    pub use num_traits::Float;
}

#[cfg(feature = "alloc")]
pub mod automaton;
#[cfg(feature = "alloc")]
pub mod chisel;
#[cfg(feature = "alloc")]
pub mod chokepoints;
#[cfg(feature = "alloc")]
pub mod city;
#[cfg(feature = "crowds")]
pub mod crowds;
#[macro_use]
mod direction_set;
pub mod direction4;
pub mod direction6;
#[cfg(feature = "alloc")]
pub mod dungeon;
#[cfg(feature = "evolve")]
pub mod evolve;
pub mod fixed;
#[cfg(feature = "alloc")]
pub mod generators;
mod grid_coord_2d;
pub mod grid_rect;
mod hex_coord;
#[cfg(feature = "alloc")]
pub mod infinite;
#[cfg(feature = "alloc")]
pub mod labyrinth;
#[cfg(feature = "moving-ai")]
pub mod moving_ai;
#[cfg(feature = "alloc")]
pub mod noise;
#[cfg(feature = "alloc")]
pub mod path;
#[cfg(feature = "heuristic-search")]
pub mod planning;
#[cfg(feature = "alloc")]
pub mod postprocess;
#[cfg(feature = "puzzles")]
pub mod puzzle;
#[cfg(feature = "alloc")]
pub mod registry;
#[cfg(feature = "representations")]
pub mod representations;

#[cfg(any(
    feature = "unicode-renderer",
    feature = "pgm-renderer",
    feature = "svg-renderer"
))]
pub mod renderers;
#[cfg(feature = "alloc")]
pub mod rewrite;
#[cfg(feature = "alloc")]
pub mod room4;
#[cfg(feature = "alloc")]
pub mod room4_list;
#[cfg(feature = "rrt")]
pub mod rrt;
#[cfg(any(
    feature = "solver-astar",
    feature = "solver-bfs",
    feature = "solver-dead-end",
    feature = "solver-dfs",
))]
pub mod solvers;
#[cfg(feature = "alloc")]
pub mod stats;
#[cfg(any(
    feature = "binary-format",
    feature = "json-format",
    feature = "file-io"
))]
pub mod storage;
#[cfg(feature = "alloc")]
pub mod topology;
#[cfg(feature = "alloc")]
pub mod visibility;
#[cfg(feature = "alloc")]
mod wall4_grid;
#[cfg(feature = "alloc")]
mod wall6_grid;
#[cfg(feature = "alloc")]
mod wall_cell;
#[cfg(feature = "alloc")]
pub mod wfc;
#[cfg(feature = "alloc")]
pub mod zones;

/// Re-exports of the most common types, for a single glob import.
pub mod preamble {
    pub use crate::direction4::{Direction4, Direction4Iterator};
    pub use crate::direction6::{Direction6, Direction6Iterator};
    #[cfg(feature = "alloc")]
    pub use crate::dungeon::{DungeonGrid, DungeonType, TileType};
    pub use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D, LinearizeCoords2D};
    pub use crate::grid_rect::GridRect;
    pub use crate::hex_coord::HexCoord;
    #[cfg(feature = "alloc")]
    pub use crate::path::Path;
    #[cfg(feature = "representations")]
    pub use crate::representations::{
        AdjacencyList, Edge, EdgeList, HexAdjacencyList, HexEdge, HexEdgeList, HexWeightedEdge,
        PassabilityGrid, WeightedAdjacencyList, WeightedEdge, WeightedEdgeList,
        WeightedHexAdjacencyList, WeightedHexEdgeList,
    };
    #[cfg(feature = "alloc")]
    pub use crate::room4::{Door4, Room4, Wall4};
    #[cfg(feature = "alloc")]
    pub use crate::room4_list::{Room4List, RoomIndex};
    #[cfg(feature = "solver-astar")]
    pub use crate::solvers::AStarSolver;
    #[cfg(feature = "solver-bfs")]
    pub use crate::solvers::BfsSolver;
    #[cfg(feature = "solver-dead-end")]
    pub use crate::solvers::DeadEndFillingSolver;
    #[cfg(feature = "solver-dfs")]
    pub use crate::solvers::DfsSolver;
    #[cfg(any(
        feature = "solver-astar",
        feature = "solver-bfs",
        feature = "solver-dead-end",
        feature = "solver-dfs",
    ))]
    pub use crate::solvers::MazeSolver;
    #[cfg(feature = "alloc")]
    pub use crate::stats::MazeStats;
    #[cfg(feature = "alloc")]
    pub use crate::topology::{CellId, HexTopology, PassageGrid, Point2, SquareTopology, Topology};
    #[cfg(feature = "alloc")]
    pub use crate::wall4_grid::Wall4Grid;
    #[cfg(feature = "alloc")]
    pub use crate::wall6_grid::{Wall6, Wall6Grid};
}
