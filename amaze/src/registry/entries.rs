//! The registered generators and the adapters that run them from [`Settings`].

use super::{Category, Generator, Map, Param, ParamKind, Settings, Trace, Value};
use crate::automaton::{CellularAutomaton, Rule};
use crate::chisel::{ChiseledPath, SketchPath, WINDING};
#[cfg(feature = "circuit")]
use crate::city::CircuitBoard;
use crate::city::{BlockCity, LandUseGrowth, LightCycles, MedievalTown, RoadGrowth, TensorStreets};
#[cfg(feature = "routing")]
use crate::dungeon::RoutedRooms;
use crate::dungeon::pinwheel::break_pinwheels;
use crate::dungeon::{
    Aggregation, AntCaves, BspDungeon, Cathedral, CaveDungeon, Course, CyclicDungeon,
    DiffusionLimitedAggregation, DrunkardsWalk, DungeonGrid, Gauntlet, GridDungeon, Islands,
    NoiseCaves, NoiseKind, ReactionDiffusion, RoomAccretion, RoomsAndMazes, SpaceColonization,
    TemplateLevel, TileType, TinyKeep, Tunnelers, VoronoiHive,
};
use crate::generators::{
    AldousBroder, BlobbyDivision, EdgeWeights, FastForwardAldousBroder, FractalMaze, GrowingTree,
    Houston, HuntAndKill, Kruskal, MazeGenerator, MixedCell, NewestCell, OldestCell, OriginShift,
    Prim, RandomCell, RecursiveBacktracker, RecursiveDivision, ReverseAldousBroder, RoomMaze,
    SlotWeights, TruePrim, WeightedKruskal, Wilson, place_rooms,
};
use crate::grid_coord_2d::GridCoord2D;
use crate::infinite::InfiniteMaze;
use crate::labyrinth::unicursal;
use crate::postprocess::braid;
use crate::prelude_alloc::*;
use crate::rewrite::{Program, examples};
#[cfg(feature = "rrt")]
use crate::rrt::RrtNetwork;
use crate::topology::{PassageGrid, Square8Topology, SquareTopology, Topology};
use crate::wfc::{BlockSynthesis, OverlappingModel, samples, samples::roads};
#[cfg(feature = "evolve")]
use crate::{
    city::CityGrid,
    evolve::{
        LevelRepair, MissionElite, MissionExplorer, MissionMeasure, RoadElite, RoadExplorer,
        SampleEvolver,
    },
};

/// Every registered generator, in the order [`super::all`] returns them.
pub(super) static ALL: &[Generator] = &[
    weighted_maze(
        "recursive-backtracker",
        "Recursive backtracker",
        "Long winding corridors with few dead ends.",
        |s, t| {
            let generator = RecursiveBacktracker::new(s.seed).with_slot_weights(bias(s));
            braided(s, generator.generate_with(square(s), t))
        },
    ),
    maze(
        "wilson",
        "Wilson",
        "A uniform spanning tree from loop-erased random walks.",
        |s, t| braided(s, Wilson::new(s.seed).generate_with(square(s), t)),
    ),
    maze(
        "aldous-broder",
        "Aldous-Broder",
        "A uniform spanning tree from one random walk.",
        |s, t| braided(s, AldousBroder::new(s.seed).generate_with(square(s), t)),
    ),
    maze(
        "reverse-aldous-broder",
        "Reverse Aldous-Broder",
        "A uniform spanning tree that finishes faster than Aldous-Broder.",
        |s, t| {
            braided(
                s,
                ReverseAldousBroder::new(s.seed).generate_with(square(s), t),
            )
        },
    ),
    maze(
        "fast-forward-aldous-broder",
        "Fast-forward Aldous-Broder",
        "Aldous-Broder that jumps straight to the next new cell once its walk dawdles; at most 64 × 64.",
        |s, t| {
            let s = &capped(s, 64);
            braided(
                s,
                FastForwardAldousBroder::new(s.seed).generate_with(square(s), t),
            )
        },
    ),
    maze(
        "houston",
        "Houston",
        "Aldous-Broder until a third is visited, then Wilson.",
        |s, t| braided(s, Houston::new(s.seed).generate_with(square(s), t)),
    ),
    weighted_maze(
        "kruskal",
        "Kruskal",
        "Joins random walls between separate regions; many short dead ends.",
        |s, t| {
            braided(
                s,
                Kruskal::new(s.seed)
                    .with_slot_weights(bias(s))
                    .generate_with(square(s), t),
            )
        },
    ),
    weighted_maze(
        "prim",
        "Prim",
        "Grows from one cell through random frontier cells; radial texture; at most 128 × 128 with a direction bias.",
        |s, t| {
            // A bias makes every pick scan the frontier, quadratic in the cells.
            let weights = bias(s);
            let s = &if weights.is_uniform() {
                s.clone()
            } else {
                capped(s, 128)
            };
            braided(
                s,
                Prim::new(s.seed)
                    .with_slot_weights(weights)
                    .generate_with(square(s), t),
            )
        },
    ),
    maze(
        "true-prim",
        "True Prim",
        "Prim over random edge weights; even more short dead ends.",
        |s, t| braided(s, TruePrim::new(s.seed).generate_with(square(s), t)),
    ),
    weighted_maze(
        "hunt-and-kill",
        "Hunt and kill",
        "Random walks that restart beside the carved area; long passages.",
        |s, t| {
            braided(
                s,
                HuntAndKill::new(s.seed)
                    .with_slot_weights(bias(s))
                    .generate_with(square(s), t),
            )
        },
    ),
    maze(
        "recursive-division",
        "Recursive division",
        "Splits open space with walls that each have one door; long straight walls.",
        |s, t| {
            braided(
                s,
                RecursiveDivision::new(s.seed).generate_with(square(s), t),
            )
        },
    ),
    maze(
        "blobby-division",
        "Blobby division",
        "Recursive division along organic region borders.",
        |s, t| braided(s, BlobbyDivision::new(s.seed).generate_with(square(s), t)),
    ),
    Generator {
        params: &[
            float("braid", "Braid", 0.0, 1.0, 0.0),
            choice(
                "selector",
                "Grow from",
                &[
                    "Newest cell",
                    "Oldest cell",
                    "Random cell",
                    "Newest or random",
                ],
                0,
            ),
        ],
        ..maze(
            "growing-tree-selector",
            "Growing tree with selector",
            "Growing tree whose next cell is the newest, oldest, a random one or a mix; from backtracker to Prim texture.",
            growing_tree,
        )
    },
    Generator {
        params: &[
            float("braid", "Braid", 0.0, 1.0, 0.0),
            choice("weights", "Weights", &["Directional", "Noise"], 1),
            float("bias", "Horizontal bias", -1.0, 1.0, 0.5),
            float("frequency", "Noise frequency", 0.02, 0.5, 0.15),
            float("strength", "Noise strength", 0.0, 1.0, 0.7),
        ],
        ..maze(
            "weighted-kruskal",
            "Weighted Kruskal",
            "Kruskal over weighted walls: passages flow in one direction or swirl with noise.",
            weighted_kruskal,
        )
    },
    Generator {
        params: &[
            float("braid", "Braid", 0.0, 1.0, 0.0),
            int("shifts", "Shifts per cell", 0, 50, 10),
        ],
        ..maze(
            "origin-shift",
            "Origin Shift",
            "Moves the root of a rooted tree around; the maze stays perfect after every shift.",
            |s, t| {
                braided(
                    s,
                    OriginShift::new(s.seed)
                        .with_shifts_per_cell(uint(s, 1))
                        .generate_with(square(s), t),
                )
            },
        )
    },
    Generator {
        default_size: (27, 27),
        params: &[
            float("braid", "Braid", 0.0, 1.0, 0.0),
            int("block", "Block cells", 2, 8, 3),
        ],
        ..maze(
            "fractal-maze",
            "Fractal maze",
            "Every cell of a small maze holds another, levels deep, up to the map size.",
            fractal,
        )
    },
    Generator {
        params: &[
            float("braid", "Braid", 0.0, 1.0, 0.0),
            int("rooms", "Rooms", 0, 40, 6),
            int("extra-doors", "Extra doors", 0, 20, 3),
        ],
        ..maze(
            "room-maze",
            "Maze around rooms",
            "Open rooms first, a backtracker maze around them, doors joining both.",
            |s, t| {
                let topology = square(s);
                let rooms = place_rooms(&topology, uint(s, 1), 3, 6, s.seed);
                braided(
                    s,
                    RoomMaze::new(&rooms, RecursiveBacktracker::new(s.seed), s.seed)
                        .with_extra_doors(uint(s, 2))
                        .generate_with(topology, t),
                )
            },
        )
    },
    Generator {
        params: &[],
        ..maze(
            "unicursal-labyrinth",
            "Unicursal labyrinth",
            "A maze of half the size doubled so one path runs along both sides of every passage.",
            |s, _| {
                let half = SquareTopology::new((s.width / 2).max(1), (s.height / 2).max(1));
                Map::Maze(unicursal(&Wilson::new(s.seed).generate(half)))
            },
        )
    },
    Generator {
        params: &[int("block", "Block cells", 4, 64, 16)],
        ..maze(
            "block-synthesis",
            "Block synthesis",
            "Tiled WFC with the 16 road pieces, solved in overlapping blocks; roads need not connect; at most 64 × 64.",
            |s, _| {
                let s = &capped(s, 64);
                let tiles = BlockSynthesis::new(&roads(), s.seed)
                    .with_block(uint(s, 0))
                    .solve(s.width, s.height);
                Map::Maze(road_maze(square(s), &tiles.unwrap_or_default()))
            },
        )
    },
    Generator {
        default_size: (32, 28),
        params: &[],
        ..maze(
            "sketch-path",
            "Sketch path",
            "A chiseled path from start to goal through the blocks of a fixed 8 × 7 winding sketch, scaled to the largest size that fits.",
            |s, _| {
                let sketch =
                    SketchPath::parse(WINDING, sketch_scale(s)).expect("the sketch parses");
                let masks = sketch.generate(s.seed).unwrap_or_default();
                let tiles: Vec<usize> = masks.into_iter().map(usize::from).collect();
                Map::Maze(road_maze(
                    SquareTopology::new(sketch.width(), sketch.height()),
                    &tiles,
                ))
            },
        )
    },
    Generator {
        id: "bsp-dungeon",
        name: "BSP dungeon",
        description: "Splits the map into leaves, puts a room in each and joins siblings.",
        category: Category::Dungeon,
        default_size: (80, 50),
        params: &[
            int("min-leaf", "Minimum leaf", 4, 30, 8),
            int("min-room", "Minimum room", 2, 20, 3),
        ],
        build: |s, t| {
            Map::Dungeon(
                // A room keeps a wall inside its leaf: at most `min-leaf − 2`.
                BspDungeon::new(s.seed)
                    .with_sizes(uint(s, 0), uint(s, 1).min(uint(s, 0) - 2))
                    .generate_with(s.width, s.height, t),
            )
        },
    },
    Generator {
        id: "rooms-and-mazes",
        name: "Rooms and mazes",
        description: "Rooms first, a maze in the gaps, doors between them, dead ends removed.",
        category: Category::Dungeon,
        default_size: (81, 51),
        params: &[
            int("rooms", "Room attempts", 0, 200, 40),
            int("extra-doors", "Extra doors", 0, 20, 3),
        ],
        build: |s, t| {
            Map::Dungeon(
                RoomsAndMazes::new(s.seed)
                    .with_rooms(uint(s, 0), 2, 4)
                    .with_extra_doors(uint(s, 1))
                    .generate_with(s.width, s.height, t),
            )
        },
    },
    Generator {
        id: "room-accretion",
        name: "Room accretion",
        description: "Rooms and caves grown onto each other door by door, with loops and lakes.",
        category: Category::Dungeon,
        default_size: (79, 29),
        params: &[
            int("rooms", "Room attempts", 1, 300, 60),
            int("lakes", "Lakes", 0, 10, 2),
        ],
        build: |s, t| {
            Map::Dungeon(
                RoomAccretion::new(s.seed)
                    .with_room_attempts(uint(s, 0))
                    .with_lakes(uint(s, 1))
                    .generate_with(s.width, s.height, t),
            )
        },
    },
    Generator {
        id: "cathedral",
        name: "Cathedral",
        description: "Nested splits into halls and side rooms, like early action RPG churches.",
        category: Category::Dungeon,
        default_size: (40, 40),
        params: &[float("bud-chance", "Room budding", 0.0, 1.0, 0.8)],
        build: |s, t| {
            Map::Dungeon(
                Cathedral::new(s.seed)
                    .with_bud_chance(real(s, 0))
                    .generate_with(s.width, s.height, t),
            )
        },
    },
    Generator {
        id: "caves",
        name: "Cellular caves",
        description: "Random noise smoothed by the 4-5 rule into connected caverns.",
        category: Category::Dungeon,
        default_size: (80, 50),
        params: &[
            float("fill", "Initial fill", 0.2, 0.8, 0.45),
            int("generations", "Generations", 0, 20, 5),
        ],
        build: |s, t| {
            Map::Dungeon(
                CaveDungeon::new(s.seed)
                    .with_fill(real(s, 0))
                    .with_generations(uint(s, 1))
                    .generate_with(s.width, s.height, t),
            )
        },
    },
    Generator {
        id: "infinite-maze",
        name: "Infinite maze",
        description: "An endless maze whose chunks are generated independently and always fit.",
        category: Category::Dungeon,
        default_size: (64, 48),
        params: &[
            int("chunk", "Chunk cells", 2, 32, 8),
            int("east", "Chunks east", 0, 1_000_000, 0),
            int("south", "Chunks south", 0, 1_000_000, 0),
        ],
        build: |s, _| {
            let world = InfiniteMaze::new(s.seed).with_chunk_cells(uint(s, 0));
            let side = i64::try_from(world.chunk_tiles()).expect("chunk sides are small");
            let chunks = |slot| i64::try_from(uint(s, slot)).expect("chunk offsets are bounded");
            let mut window = world.window(chunks(1) * side, chunks(2) * side, s.width, s.height);
            window.place_walls();

            Map::Dungeon(window)
        },
    },
    Generator {
        id: "land-use",
        name: "Land-use growth",
        description: "A village grows into a zoned town: road agents branch streets, developers pick lots; at most 200 × 200.",
        category: Category::City,
        default_size: (80, 60),
        params: &[int("ticks", "Ticks", 0, 200, 60)],
        build: |s, _| {
            let s = &capped(s, 200);
            Map::City(
                LandUseGrowth::new(s.seed)
                    .with_ticks(uint(s, 0))
                    .generate(s.width, s.height)
                    .city,
            )
        },
    },
    Generator {
        id: "ant-caves",
        name: "Ant caves",
        description: "Ruins dug by Langton's ants: blobs of pillars and rubble; at most 128 × 128.",
        category: Category::Dungeon,
        default_size: (80, 50),
        params: &[
            choice("rule", "Rule", &ANT_RULES, 0),
            int("ants", "Ants", 1, 12, 5),
            int("steps", "Steps per ant", 1_000, 40_000, 15_000),
        ],
        build: |s, _| {
            let s = &capped(s, 128);
            Map::Dungeon(
                AntCaves::new(s.seed)
                    .with_rule(ANT_RULES[pick(s, 0)])
                    .with_ants(uint(s, 1))
                    .with_steps(uint(s, 2))
                    .generate(s.width, s.height),
            )
        },
    },
    Generator {
        id: "reaction-diffusion",
        name: "Reaction-diffusion",
        description: "Gray-Scott stripes as walls: an organic, fingerprint-like labyrinth; at most 80 × 80.",
        category: Category::Dungeon,
        default_size: (80, 50),
        params: &[
            int("steps", "Steps", 200, 6_000, 3_000),
            float("feed", "Feed rate", 0.02, 0.06, 0.029),
            float("kill", "Kill rate", 0.05, 0.07, 0.057),
        ],
        build: |s, _| {
            let s = &capped(s, 80);
            Map::Dungeon(
                ReactionDiffusion::new(s.seed)
                    .with_steps(uint(s, 0))
                    .with_rates(real(s, 1), real(s, 2))
                    .generate(s.width, s.height),
            )
        },
    },
    Generator {
        id: "noise-caves",
        name: "Noise caves",
        description: "Coherent noise cut at a threshold, then joined into one cave.",
        category: Category::Dungeon,
        default_size: (80, 50),
        params: &[
            choice("noise", "Noise", &["Perlin", "Simplex", "Worley edges"], 0),
            float("frequency", "Frequency", 0.01, 0.5, 0.08),
            int("octaves", "Octaves", 1, 8, 3),
        ],
        build: |s, t| {
            let kind = [
                NoiseKind::Perlin,
                NoiseKind::Simplex,
                NoiseKind::WorleyEdges,
            ][pick(s, 0)];
            Map::Dungeon(
                NoiseCaves::new(s.seed, kind)
                    .with_frequency(real(s, 1))
                    .with_octaves(uint(s, 2))
                    .generate_with(s.width, s.height, t),
            )
        },
    },
    Generator {
        id: "islands",
        name: "Islands",
        description: "Islands with bays in open water, stamped from circles that add or erase land.",
        category: Category::Dungeon,
        default_size: (100, 80),
        params: &[
            int("size", "Island size", 8, 120, 30),
            float("water", "Minimum water share", 0.2, 0.9, 0.5),
        ],
        build: |s, t| {
            Map::Dungeon(
                Islands::new(s.seed)
                    .with_size(uint(s, 0))
                    .with_water(real(s, 1))
                    .generate_with(s.width, s.height, t),
            )
        },
    },
    Generator {
        id: "drunkards-walk",
        name: "Drunkard's walk",
        description: "Random walkers dig until enough of the map is floor.",
        category: Category::Dungeon,
        default_size: (80, 50),
        params: &[
            float("floor", "Floor share", 0.1, 0.9, 0.5),
            int("brush", "Brush size", 1, 5, 1),
        ],
        build: |s, t| {
            Map::Dungeon(
                DrunkardsWalk::new(s.seed)
                    .with_floor_share(real(s, 0))
                    .with_brush(uint(s, 1))
                    .generate_with(s.width, s.height, t),
            )
        },
    },
    Generator {
        id: "dla",
        name: "Diffusion-limited aggregation",
        description: "Walkers stick to a growing cave, which branches like coral; at most 128 × 128.",
        category: Category::Dungeon,
        default_size: (80, 50),
        params: &[
            choice(
                "walk",
                "Walkers",
                &["Walk inwards", "Walk outwards", "Central attractor"],
                0,
            ),
            float("floor", "Floor share", 0.05, 0.6, 0.25),
        ],
        build: |s, t| {
            let s = &capped(s, 128);
            let aggregation = [
                Aggregation::WalkInwards,
                Aggregation::WalkOutwards,
                Aggregation::CentralAttractor,
            ][pick(s, 0)];
            Map::Dungeon(
                DiffusionLimitedAggregation::new(s.seed, aggregation)
                    .with_floor_share(real(s, 1))
                    .generate_with(s.width, s.height, t),
            )
        },
    },
    Generator {
        id: "voronoi-hive",
        name: "Voronoi hive",
        description: "Voronoi cells become rooms, with doors along a spanning tree and some loops.",
        category: Category::Dungeon,
        default_size: (80, 50),
        params: &[
            int("cells", "Cells", 2, 200, 32),
            float("loops", "Loop share", 0.0, 1.0, 0.2),
        ],
        build: |s, t| {
            Map::Dungeon(
                VoronoiHive::new(s.seed)
                    .with_cells(uint(s, 0))
                    .with_loop_share(real(s, 1))
                    .generate_with(s.width, s.height, t),
            )
        },
    },
    Generator {
        id: "tunnelers",
        name: "Tunnelers",
        description: "Agents dig corridors, turn, branch and drop rooms as they go.",
        category: Category::Dungeon,
        default_size: (80, 50),
        params: &[
            float("floor", "Floor share", 0.1, 0.8, 0.4),
            int("lifetime", "Lifetime", 10, 1000, 240),
        ],
        build: |s, t| {
            Map::Dungeon(
                Tunnelers::new(s.seed)
                    .with_floor_share(real(s, 0))
                    .with_lifetime(uint(s, 1))
                    .generate_with(s.width, s.height, t),
            )
        },
    },
    Generator {
        id: "space-colonization",
        name: "Space colonization",
        description: "Branches grow towards scattered attractors, like roots or rivers; at most 96 × 96.",
        category: Category::Dungeon,
        default_size: (80, 50),
        params: &[
            int("attractors", "Attractors", 10, 2000, 300),
            int("trunk", "Trunk width", 1, 5, 2),
        ],
        build: |s, t| {
            let s = &capped(s, 96);
            Map::Dungeon(
                SpaceColonization::new(s.seed)
                    .with_count(uint(s, 0))
                    .with_trunk(uint(s, 1))
                    .generate_with(s.width, s.height, t),
            )
        },
    },
    Generator {
        id: "tinykeep",
        name: "TinyKeep",
        description: "Rooms scattered in a disc and pushed apart, the large ones joined along a Delaunay tree; sized by its rooms.",
        category: Category::Dungeon,
        default_size: (80, 50),
        params: &[
            int("rooms", "Rooms", 0, 150, 40),
            int("max-room", "Largest room", 3, 20, 11),
            float("loops", "Loop share", 0.0, 1.0, 0.15),
        ],
        build: |s, t| {
            Map::Dungeon(
                TinyKeep::new(s.seed)
                    .with_rooms(uint(s, 0), uint(s, 1))
                    .with_loop_share(real(s, 2))
                    .generate_with(t),
            )
        },
    },
    Generator {
        id: "grid-dungeon",
        name: "Grid dungeon",
        description: "One room or junction per macro cell, joined where a Wilson maze over the cells has passages.",
        category: Category::Dungeon,
        default_size: (81, 54),
        params: &[
            int("cell", "Macro cell", 5, 20, 9),
            float("rooms", "Room chance", 0.0, 1.0, 0.75),
            int("loops", "Extra links", 0, 20, 2),
        ],
        build: |s, t| {
            let cell = uint(s, 0);
            Map::Dungeon(
                GridDungeon::new(
                    s.seed,
                    (s.width / cell).max(1),
                    (s.height / cell).max(1),
                    Wilson::new,
                )
                .with_cell_size(cell)
                .with_room_chance(real(s, 1))
                .with_extra_links(uint(s, 2))
                .generate_with(t),
            )
        },
    },
    Generator {
        id: "cyclic-dungeon",
        name: "Cyclic dungeon",
        description: "Rooms on cycles grown by rewrite rules, with locked shortcuts and the goal behind a lock.",
        category: Category::Dungeon,
        default_size: (54, 45),
        params: &[
            int("cell", "Macro cell", 5, 20, 9),
            int("rewrites", "Rewrites", 0, 40, 8),
        ],
        build: |s, t| {
            let cell = uint(s, 0);
            Map::Dungeon(
                CyclicDungeon::new(s.seed)
                    .with_cell_size(cell)
                    .with_rewrites(uint(s, 1))
                    .generate_with((s.width / cell).max(2), (s.height / cell).max(2), t)
                    .grid,
            )
        },
    },
    Generator {
        id: "gauntlet",
        name: "Gauntlet",
        description: "Wide rooms strung along one winding course without branches, one-way or looped.",
        category: Category::Dungeon,
        default_size: (100, 70),
        params: &[
            choice("course", "Course", &["One-way", "Loop"], 0),
            int("width", "Minimum width", 3, 12, 5),
            float("winding", "Winding", 0.0, 1.0, 0.6),
        ],
        build: |s, t| {
            let course = [Course::OneWay, Course::Loop][pick(s, 0)];
            Map::Dungeon(
                Gauntlet::new(s.seed, course)
                    .with_width(uint(s, 1))
                    .with_winding(real(s, 2))
                    .generate_with(s.width, s.height, t),
            )
        },
    },
    Generator {
        id: "template-level",
        name: "Template level",
        description: "A path of 10 × 8 template rooms from top to bottom row, Spelunky style.",
        category: Category::Dungeon,
        default_size: (40, 32),
        params: &[],
        build: |s, t| {
            Map::Dungeon(
                TemplateLevel::new(s.seed)
                    .with_rooms((s.width / 10).max(1), (s.height / 8).max(1))
                    .generate_with(t),
            )
        },
    },
    Generator {
        id: "automaton-maze",
        name: "Automaton maze",
        description: "Life-like rules grow maze walls from random noise, then the fewest walls that join every region are removed.",
        category: Category::Dungeon,
        default_size: (60, 40),
        params: &[
            choice("rule", "Rule", &["Maze B3/S12345", "Mazectric B3/S1234"], 0),
            float("density", "Initial walls", 0.05, 0.95, 0.3),
            int("generations", "Generations", 0, 400, 200),
        ],
        build: |s, _| Map::Dungeon(automaton_maze(s)),
    },
    Generator {
        id: "overlapping-wfc",
        name: "Overlapping WFC",
        description: "Wave Function Collapse that copies the N × N patterns of a small room or cave sample; at most 128 × 128.",
        category: Category::Dungeon,
        default_size: (40, 24),
        params: &[
            choice("sample", "Sample", &["Rooms", "Caves"], 0),
            int("pattern", "Pattern size", 2, 4, 3),
        ],
        build: |s, _| {
            let s = &capped(s, 128);
            let (width, height) = (s.width, s.height);
            let sample = [samples::DUNGEON, samples::CAVE][pick(s, 0)];
            let rows = OverlappingModel::learn(sample, uint(s, 1))
                .expect("the samples are larger than any pattern")
                .generate(width, height, s.seed)
                .unwrap_or_default();
            Map::Dungeon(rows_map(width, height, &rows, |c| c == '.'))
        },
    },
    Generator {
        id: "rewrite-rules",
        name: "Rewrite rules",
        description: "MarkovJunior-style pattern rules rewrite rock into a maze or a blob until none applies; at most 64 × 64.",
        category: Category::Dungeon,
        default_size: (31, 21),
        params: &[choice(
            "program",
            "Program",
            &["Backtracker maze", "Growing maze", "Growth"],
            0,
        )],
        build: |s, _| {
            let program = [
                examples::MAZE_BACKTRACKER,
                examples::MAZE_GROWTH,
                examples::GROWTH,
            ][pick(s, 0)];
            let s = &capped(s, 64);
            let (width, height) = (s.width, s.height);
            let rows = Program::parse(program)
                .expect("the example programs parse")
                .run(width, height, s.seed);
            Map::Dungeon(rows_map(width, height, &rows, |c| c != 'B'))
        },
    },
    Generator {
        id: "chiseled-path",
        name: "Chiseled path",
        description: "Closes random cells while the corners stay joined, leaving one path that never touches itself; at most 64 × 64.",
        category: Category::Dungeon,
        default_size: (32, 20),
        params: &[],
        build: |s, _| {
            let s = &capped(s, 64);
            let (width, height) = (s.width, s.height);
            let topology = SquareTopology::new(width, height);
            let goal = (width * height).saturating_sub(1);
            let open = ChiseledPath::new(&topology, 0, goal, s.seed)
                .carve()
                .unwrap_or_default();
            Map::Dungeon(floor_map(width, height, |cell| {
                open.get(cell).copied().unwrap_or(false)
            }))
        },
    },
    Generator {
        id: "block-city",
        name: "Block city",
        description: "Splits the map into blocks along roads, widest first, into a grid city.",
        category: Category::City,
        default_size: (96, 64),
        params: &[
            int("min-block", "Minimum block", 3, 30, 5),
            float("parks", "Parks", 0.0, 1.0, 0.1),
            boolean("river", "River", false),
        ],
        build: |s, _| {
            Map::City(
                BlockCity::new(s.seed)
                    .with_min_block(uint(s, 0))
                    .with_open_space(real(s, 1), 0.04)
                    .with_river(flag(s, 2))
                    .generate(s.width, s.height),
            )
        },
    },
    Generator {
        id: "light-cycles",
        name: "Light cycles",
        description: "Riders leave trails that never run side by side; a circuit-like network.",
        category: Category::City,
        default_size: (96, 64),
        params: &[
            int("cycles", "Riders", 1, 500, 60),
            int("min-run", "Minimum run", 1, 20, 4),
        ],
        build: |s, _| {
            Map::City(
                LightCycles::new(s.seed)
                    .with_cycles(uint(s, 0))
                    .with_min_run(uint(s, 1))
                    .generate(s.width, s.height),
            )
        },
    },
    Generator {
        id: "road-growth",
        name: "Road growth",
        description: "Highways and streets grow segment by segment and snap to crossings.",
        category: Category::City,
        default_size: (128, 96),
        params: &[
            int("segments", "Segments", 10, 3000, 500),
            float("branching", "Branching", 0.0, 1.0, 0.4),
        ],
        build: |s, _| {
            Map::City(
                RoadGrowth::new(s.seed)
                    .with_segments(uint(s, 0))
                    .with_branch_chance(real(s, 1))
                    .generate(s.width, s.height),
            )
        },
    },
    Generator {
        id: "tensor-streets",
        name: "Tensor streets",
        description: "Streets follow a field blended from grids and radial patterns.",
        category: Category::City,
        default_size: (128, 96),
        params: &[
            int("grids", "Grid patterns", 0, 6, 2),
            int("radials", "Radial patterns", 0, 4, 1),
        ],
        build: |s, _| {
            Map::City(
                TensorStreets::new(s.seed)
                    .with_bases(uint(s, 0), uint(s, 1))
                    .generate(s.width, s.height),
            )
        },
    },
    Generator {
        id: "medieval-town",
        name: "Medieval town",
        description: "Voronoi wards inside a wall with gates, farmland outside.",
        category: Category::City,
        default_size: (80, 80),
        params: &[
            int("wards", "Wards", 3, 60, 16),
            int("gates", "Gates", 0, 8, 4),
        ],
        build: |s, _| {
            Map::City(
                MedievalTown::new(s.seed)
                    .with_wards(uint(s, 0))
                    .with_gates(uint(s, 1))
                    .generate(s.width, s.height),
            )
        },
    },
    #[cfg(feature = "evolve")]
    Generator {
        id: "evolved-wfc",
        name: "Evolved WFC",
        description: "Overlapping WFC from a 6 × 6 sample evolved to hit a floor share in one region; at most 40 × 40.",
        category: Category::Dungeon,
        default_size: (40, 24),
        params: &[
            float("open", "Floor share", 0.3, 0.8, 0.55),
            int("evaluations", "Evaluations", 1, 600, 150),
        ],
        build: |s, _| Map::Dungeon(evolved_wfc(&capped(s, 40))),
    },
    #[cfg(feature = "evolve")]
    Generator {
        id: "repaired-caves",
        name: "Repaired caves",
        description: "Cellular-automaton caves joined by evolved repair: tunnel or fill, whichever edits fewer tiles; at most 64 × 64.",
        category: Category::Dungeon,
        default_size: (64, 40),
        params: &[
            float("density", "Rock density", 0.35, 0.6, 0.47),
            int("evaluations", "Evaluations", 0, 10_000, 1_500),
        ],
        build: |s, _| Map::Dungeon(repaired_caves(&capped(s, 64))),
    },
    #[cfg(feature = "evolve")]
    Generator {
        id: "mission-elites",
        name: "Mission elites",
        description: "Lock-and-key dungeons from a MAP-Elites archive, picked by locks and linearity.",
        category: Category::Dungeon,
        default_size: (72, 54),
        params: &[
            float("locks", "Locked doors", 0.0, 1.0, 0.3),
            float("linearity", "Linearity", 0.0, 1.0, 0.5),
            int("evaluations", "Evaluations", 50, 5_000, 600),
        ],
        build: |s, _| {
            let wanted = [real(s, 0), real(s, 1)];
            let elites = MissionExplorer::new(
                (s.width / 9).max(2),
                (s.height / 9).max(2),
                [MissionMeasure::Locks, MissionMeasure::Linearity],
            )
            .with_evaluations(uint(s, 2) as u64)
            .run(s.seed);
            let distance = |e: &MissionElite| {
                (e.measures[0] - wanted[0]).powi(2) + (e.measures[1] - wanted[1]).powi(2)
            };

            Map::Dungeon(
                elites
                    .into_iter()
                    .min_by(|a, b| distance(a).total_cmp(&distance(b)))
                    .map_or_else(|| DungeonGrid::new(s.width, s.height), |e| e.layout.grid),
            )
        },
    },
    #[cfg(feature = "evolve")]
    Generator {
        id: "elite-lanes",
        name: "Elite lanes",
        description: "Road networks from a MAP-Elites archive, picked by how many roads can close without cutting anyone off; at most 72 × 72.",
        category: Category::City,
        default_size: (72, 48),
        params: &[
            float("redundancy", "Redundancy", 0.0, 1.0, 0.5),
            int("evaluations", "Evaluations", 50, 5_000, 1_000),
        ],
        build: |s, _| Map::City(elite_lanes(&capped(s, 72))),
    },
    #[cfg(feature = "circuit")]
    Generator {
        id: "circuit-board",
        name: "Circuit board",
        description: "Chips with pads joined by routed traces, like a printed circuit board.",
        category: Category::City,
        default_size: (96, 64),
        params: &[
            int("chips", "Chips", 1, 40, 10),
            int("nets", "Nets", 0, 100, 24),
        ],
        build: |s, _| {
            Map::City(
                CircuitBoard::new(s.seed)
                    .with_chips(uint(s, 0))
                    .with_nets(uint(s, 1))
                    .generate(s.width, s.height),
            )
        },
    },
    #[cfg(feature = "routing")]
    Generator {
        id: "routed-rooms",
        name: "Routed rooms",
        description: "Rooms whose corridors are routed all at once, so they bend rarely and keep apart.",
        category: Category::Dungeon,
        default_size: (80, 50),
        params: &[
            int("rooms", "Rooms", 1, 40, 12),
            float("loops", "Loop share", 0.0, 1.0, 0.2),
        ],
        build: |s, _| {
            Map::Dungeon(
                RoutedRooms::new(s.seed)
                    .with_rooms(uint(s, 0))
                    .with_loop_share(real(s, 1))
                    .generate(s.width, s.height),
            )
        },
    },
    #[cfg(feature = "rrt")]
    Generator {
        id: "rrt-caves",
        name: "RRT caves",
        description: "A rapidly-exploring random tree from the middle, carved as tunnels that widen towards the trunk.",
        category: Category::Dungeon,
        default_size: (60, 40),
        params: RRT_PARAMS,
        build: |s, _| Map::Dungeon(rrt(s).generate(s.width, s.height)),
    },
    #[cfg(feature = "rrt")]
    Generator {
        id: "rrt-roads",
        name: "RRT roads",
        description: "A rapidly-exploring random tree drawn as roads: arterials on the trunk, alleys on the twigs.",
        category: Category::City,
        default_size: (60, 40),
        params: RRT_PARAMS,
        build: |s, _| Map::City(rrt(s).generate_roads(s.width, s.height)),
    },
];

/// The parameters every maze shares: how many dead ends to braid away.
static MAZE_PARAMS: &[Param] = &[float("braid", "Braid", 0.0, 1.0, 0.0)];

/// The parameters of mazes that take [`SlotWeights`]: braiding, then a bias between
/// north–south (-1) and east–west (1) passages.
static WEIGHTED_PARAMS: &[Param] = &[
    float("braid", "Braid", 0.0, 1.0, 0.0),
    float("bias", "Direction bias", -1.0, 1.0, 0.0),
];

/// Returns a maze entry like [`maze`] that also takes a direction bias.
const fn weighted_maze(
    id: &'static str,
    name: &'static str,
    description: &'static str,
    build: fn(&Settings, &mut Trace) -> Map,
) -> Generator {
    Generator {
        params: WEIGHTED_PARAMS,
        ..maze(id, name, description, build)
    }
}

/// Returns the slot weights of the direction bias: up to 8 : 1 for east–west passages at
/// 1, for north–south ones at -1, uniform at 0.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the weights lie in 1..=8"
)]
fn bias(settings: &Settings) -> SlotWeights {
    let bias = real(settings, 1);
    let weight = |b: f64| 8.0_f64.powf(b.max(0.0)).round() as u32;

    SlotWeights {
        horizontal: weight(bias),
        vertical: weight(-bias),
        layer: 1,
    }
}

/// Returns a maze entry on a square grid whose `build` carves and braids.
const fn maze(
    id: &'static str,
    name: &'static str,
    description: &'static str,
    build: fn(&Settings, &mut Trace) -> Map,
) -> Generator {
    Generator {
        id,
        name,
        description,
        category: Category::Maze,
        default_size: (30, 20),
        params: MAZE_PARAMS,
        build,
    }
}

/// Braids the share of dead ends set by the first parameter out of `grid`.
fn braided(settings: &Settings, mut grid: PassageGrid<SquareTopology>) -> Map {
    braid(&mut grid, real(settings, 0), settings.seed);

    Map::Maze(grid)
}

/// Returns an integer parameter.
const fn int(id: &'static str, name: &'static str, min: i64, max: i64, default: i64) -> Param {
    Param {
        id,
        name,
        kind: ParamKind::Int { min, max },
        default: Value::Int(default),
    }
}

/// Returns a real-number parameter.
const fn float(id: &'static str, name: &'static str, min: f64, max: f64, default: f64) -> Param {
    Param {
        id,
        name,
        kind: ParamKind::Float { min, max },
        default: Value::Float(default),
    }
}

/// Returns an on-off parameter.
const fn boolean(id: &'static str, name: &'static str, default: bool) -> Param {
    Param {
        id,
        name,
        kind: ParamKind::Bool,
        default: Value::Bool(default),
    }
}

/// Returns a parameter choosing one of `options`.
const fn choice(
    id: &'static str,
    name: &'static str,
    options: &'static [&'static str],
    default: usize,
) -> Param {
    Param {
        id,
        name,
        kind: ParamKind::Choice(options),
        default: Value::Choice(default),
    }
}

/// Returns the settings with their size cut to at most `side` on each axis, so a map, a
/// link or the CLI cannot ask a slow generator for minutes of work.
///
/// shortcut: generators whose time grows faster than linearly with the cells draw at most
/// this size and return a smaller map; lift the cap once they scale.
fn capped(settings: &Settings, side: usize) -> Settings {
    Settings {
        width: settings.width.min(side),
        height: settings.height.min(side),
        ..settings.clone()
    }
}

/// Columns and rows of blocks in [`WINDING`].
const WINDING_BLOCKS: (usize, usize) = (8, 7);

/// Returns how many cells each block of [`WINDING`] spans so the sketch fills as much of
/// the settings' size as it can: at least 1, at most 8.
fn sketch_scale(settings: &Settings) -> usize {
    let (columns, rows) = WINDING_BLOCKS;

    (settings.width / columns)
        .min(settings.height / rows)
        .clamp(1, 8)
}

/// Returns the square topology of the settings' size.
fn square(settings: &Settings) -> SquareTopology {
    SquareTopology::new(settings.width, settings.height)
}

/// Returns parameter `index` as a count; the registry clamps it to a non-negative range.
fn uint(settings: &Settings, index: usize) -> usize {
    match settings.values[index] {
        Value::Int(v) => usize::try_from(v).unwrap_or(0),
        _ => 0,
    }
}

/// Returns parameter `index` as a real number.
fn real(settings: &Settings, index: usize) -> f64 {
    match settings.values[index] {
        Value::Float(v) => v,
        _ => 0.0,
    }
}

/// Returns parameter `index` as on or off.
fn flag(settings: &Settings, index: usize) -> bool {
    matches!(settings.values[index], Value::Bool(true))
}

/// Returns parameter `index` as an option index.
fn pick(settings: &Settings, index: usize) -> usize {
    match settings.values[index] {
        Value::Choice(v) => v,
        _ => 0,
    }
}

/// Runs the growing tree with the cell selector of the second parameter.
fn growing_tree(settings: &Settings, trace: &mut Trace) -> Map {
    let (seed, topology) = (settings.seed, square(settings));
    let grid = match pick(settings, 1) {
        0 => GrowingTree::new(seed, NewestCell).generate_with(topology, trace),
        1 => GrowingTree::new(seed, OldestCell).generate_with(topology, trace),
        2 => GrowingTree::new(seed, RandomCell).generate_with(topology, trace),
        _ => GrowingTree::new(seed, MixedCell::default()).generate_with(topology, trace),
    };

    braided(settings, grid)
}

/// Runs weighted Kruskal with directional or noise weights.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the weights lie in small ranges"
)]
fn weighted_kruskal(settings: &Settings, trace: &mut Trace) -> Map {
    let weights = if pick(settings, 1) == 0 {
        EdgeWeights::Directional {
            bias: real(settings, 2) as f32,
        }
    } else {
        EdgeWeights::Noise {
            frequency: real(settings, 3) as f32,
            strength: real(settings, 4) as f32,
        }
    };

    braided(
        settings,
        WeightedKruskal::new(settings.seed, weights).generate_with(square(settings), trace),
    )
}

/// Runs a fractal maze of Wilson blocks, as many levels deep as fit the larger side.
fn fractal(settings: &Settings, trace: &mut Trace) -> Map {
    let block = uint(settings, 1);
    let side = settings.width.max(settings.height);
    let mut levels = 1;
    while block
        .checked_pow(levels + 1)
        .is_some_and(|width| width <= side)
    {
        levels += 1;
    }

    braided(
        settings,
        FractalMaze::new(settings.seed, block, levels as usize, Wilson::new).generate_with(trace),
    )
}

/// Returns the maze whose cell `c` has the roads of tile or mask `tiles[c]`: bit 0 north,
/// 1 east, 2 south, 3 west. Roads off the grid are dropped; missing tiles have none.
fn road_maze(topology: SquareTopology, tiles: &[usize]) -> PassageGrid<SquareTopology> {
    let mut grid = PassageGrid::new(topology);
    for (cell, &tile) in tiles.iter().enumerate().take(topology.cell_count()) {
        for slot in [SquareTopology::EAST, SquareTopology::SOUTH] {
            if tile >> slot & 1 == 1 && topology.neighbour(cell, slot).is_some() {
                grid.set_slot(cell, slot, true);
            }
        }
    }

    grid
}

/// Runs the maze rule chosen by the first parameter on random walls and joins the open
/// regions; dead cells become floor.
fn automaton_maze(settings: &Settings) -> DungeonGrid {
    let rule = [Rule::MAZE, Rule::MAZECTRIC][pick(settings, 0)];
    let mut walls = CellularAutomaton::random(
        Square8Topology::new(settings.width, settings.height),
        rule,
        settings.seed,
        real(settings, 1),
    );
    walls.run(uint(settings, 2));
    walls.connect_open_regions();

    let mut grid = floors(settings.width, settings.height, |cell| {
        !walls.is_alive(cell)
    });
    break_pinwheels(&mut grid);
    grid.place_walls();

    grid
}

/// Draws a dungeon whose floors are the cells, numbered row by row, that `floor` accepts,
/// with walls around them.
fn floor_map(width: usize, height: usize, floor: impl Fn(usize) -> bool) -> DungeonGrid {
    let mut grid = floors(width, height, floor);
    grid.place_walls();

    grid
}

/// Draws the cells, numbered row by row, that `floor` accepts as floors, without walls.
fn floors(width: usize, height: usize, floor: impl Fn(usize) -> bool) -> DungeonGrid {
    let mut grid = DungeonGrid::new(width, height);
    for cell in (0..width * height).filter(|&cell| floor(cell)) {
        grid.set(
            GridCoord2D::new(cell % width, cell / width),
            TileType::Floor,
        );
    }

    grid
}

/// Returns a dungeon whose floor is every character of `rows` where `floor` holds; rows
/// and characters past the map are cut off.
fn rows_map(width: usize, height: usize, rows: &[String], floor: fn(char) -> bool) -> DungeonGrid {
    let tiles: Vec<Vec<char>> = rows.iter().map(|row| row.chars().collect()).collect();

    floor_map(width, height, |cell| {
        tiles
            .get(cell / width)
            .and_then(|row| row.get(cell % width))
            .is_some_and(|&c| floor(c))
    })
}

/// The parameters of the RRT networks: iterations and step length.
#[cfg(feature = "rrt")]
static RRT_PARAMS: &[Param] = &[
    int("iterations", "Iterations", 10, 3_000, 400),
    float("step", "Step length", 1.0, 8.0, 3.0),
];

/// Returns the RRT network of the settings.
#[cfg(feature = "rrt")]
fn rrt(settings: &Settings) -> RrtNetwork {
    RrtNetwork::new(settings.seed)
        .with_iterations(uint(settings, 0))
        .with_step(real(settings, 1))
}

/// The ant rules offered in the registry, one letter per colour.
const ANT_RULES: [&str; 4] = ["RL", "LLRR", "RLR", "LRRRRRLLR"];

/// Grows unrepaired cellular-automaton caves and joins them with [`LevelRepair`].
#[cfg(feature = "evolve")]
fn repaired_caves(settings: &Settings) -> DungeonGrid {
    let (width, height) = (settings.width, settings.height);
    let mut rock = CellularAutomaton::random(
        Square8Topology::new(width, height),
        Rule::FOUR_FIVE,
        settings.seed,
        real(settings, 0),
    );
    rock.run(5);
    let caves = floor_map(width, height, |cell| {
        let (x, y) = (cell % width, cell / width);
        !rock.is_alive(cell) && x > 0 && y > 0 && x + 1 < width && y + 1 < height
    });

    LevelRepair::new(settings.seed)
        .with_evaluations(uint(settings, 1) as u64)
        .repair(&caves)
        .grid
}

/// Evolves a WFC sample for the requested floor share and turns its map into floor tiles.
#[cfg(feature = "evolve")]
fn evolved_wfc(settings: &Settings) -> DungeonGrid {
    let best = SampleEvolver::new(6)
        .with_output(settings.width, settings.height)
        .with_target_open(real(settings, 0))
        .with_evaluations(uint(settings, 1) as u64)
        .run(settings.seed);

    rows_map(settings.width, settings.height, &best.output, |c| c == '.')
}

/// Picks the joined road network nearest the requested redundancy, the shorter detour on
/// ties; an empty city when none joins every destination.
#[cfg(feature = "evolve")]
fn elite_lanes(settings: &Settings) -> CityGrid {
    let wanted = real(settings, 0);
    let key = |e: &RoadElite| ((e.redundancy - wanted).abs(), e.detour);

    RoadExplorer::new()
        .with_evaluations(uint(settings, 1) as u64)
        .run(settings.width, settings.height, settings.seed)
        .into_iter()
        .filter(RoadElite::joins_all)
        .min_by(|a, b| {
            key(a)
                .partial_cmp(&key(b))
                .unwrap_or(core::cmp::Ordering::Equal)
        })
        .map_or_else(
            || CityGrid::new(settings.width, settings.height),
            |e| e.city,
        )
}
