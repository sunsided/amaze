//! Procedural dungeon generation and representation.
//!
//! This module provides dungeon-specific data structures and algorithms,
//! distinct from perfect-maze generators. Dungeons consist of floor and wall
//! tiles with optional metadata (exit markers, edge masks for rendering).

pub mod accretion;
mod ants;
pub mod autotile;
mod bsp;
mod carving;
mod cathedral;
mod caves;
mod colonize;
mod cyclic;
mod dla;
mod drunkard;
mod dungeon_grid;
mod dungeon_type;
mod dyn_dungeon_grid;
mod furnish;
mod gauntlet;
pub mod generators;
pub mod grid_dungeon;
mod islands;
mod noise_caves;
#[cfg(feature = "routing")]
mod pinwheel;
mod prefab;
mod reaction_diffusion;
pub mod room_corridor;
pub mod rooms_and_mazes;
#[cfg(feature = "routing")]
mod routed;
#[cfg(all(feature = "representations", feature = "solvers"))]
pub mod solvers;
mod spelunky;
mod tile_type;
pub mod tinykeep;
pub mod tunnelers;
mod voronoi;

pub use accretion::{RoomAccretion, RoomShape};
pub use ants::AntCaves;
pub use bsp::BspDungeon;
pub use cathedral::{Cathedral, FixUp};
pub use caves::{CaveDungeon, CaveRepair};
pub use colonize::{Attractors, SpaceColonization};
#[cfg(feature = "evolve")]
pub(crate) use cyclic::Mission;
pub use cyclic::{CyclicDungeon, CyclicLayout, LockedDoor};
pub use dla::{Aggregation, DiffusionLimitedAggregation};
pub use drunkard::{DrunkardsWalk, Spawn, Symmetry};
pub use dungeon_grid::DungeonGrid;
pub use dungeon_type::DungeonType;
pub use dyn_dungeon_grid::DynDungeonGrid;
pub use furnish::{Entity, Furnisher, Placement};
pub use gauntlet::{Course, Gauntlet};
pub use generators::{
    DungeonGenerationStep, DungeonGenerationSteps, DungeonGenerationVisitor, DungeonGenerator,
    DungeonWalkGenerator, VecDungeonGenerationVisitor,
};
pub use grid_dungeon::GridDungeon;
pub use islands::Islands;
pub use noise_caves::{NoiseCaves, NoiseKind};
pub use prefab::{Prefab, PrefabError, decorate};
pub use reaction_diffusion::ReactionDiffusion;
pub use room_corridor::{RoomCorridorGenerator, RoomTag};
pub use rooms_and_mazes::RoomsAndMazes;
#[cfg(feature = "routing")]
pub use routed::RoutedRooms;
#[cfg(all(feature = "representations", feature = "solvers"))]
pub use solvers::{solve_astar, solve_bfs};
pub use spelunky::TemplateLevel;
pub use tile_type::TileType;
pub use tinykeep::TinyKeep;
pub use tunnelers::Tunnelers;
pub use voronoi::{Distance, VoronoiHive};
