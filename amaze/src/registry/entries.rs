//! The registered generators and the adapters that run them from [`Settings`].

use super::{Category, Generator, Map, Param, ParamKind, Settings, Trace, Value};
#[cfg(feature = "circuit")]
use crate::city::CircuitBoard;
use crate::city::{BlockCity, LandUseGrowth, LightCycles, MedievalTown, RoadGrowth, TensorStreets};
use crate::dungeon::{
    Aggregation, AntCaves, BspDungeon, Cathedral, CaveDungeon, DiffusionLimitedAggregation,
    DrunkardsWalk, NoiseCaves, NoiseKind, ReactionDiffusion, RoomAccretion, RoomsAndMazes,
    SpaceColonization, Tunnelers, VoronoiHive,
};
use crate::generators::{
    AldousBroder, BlobbyDivision, FastForwardAldousBroder, Houston, HuntAndKill, Kruskal,
    MazeGenerator, Prim, RecursiveBacktracker, RecursiveDivision, ReverseAldousBroder, SlotWeights,
    TruePrim, Wilson,
};
use crate::infinite::InfiniteMaze;
use crate::postprocess::braid;
use crate::topology::{PassageGrid, SquareTopology};
#[cfg(feature = "evolve")]
use crate::{
    automaton::{CellularAutomaton, Rule},
    city::CityGrid,
    dungeon::{DungeonGrid, TileType},
    evolve::{
        LevelRepair, MissionElite, MissionExplorer, MissionMeasure, RoadElite, RoadExplorer,
        SampleEvolver,
    },
    grid_coord_2d::GridCoord2D,
    topology::Square8Topology,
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
        "Aldous-Broder that jumps straight to the next new cell once its walk dawdles.",
        |s, t| {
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
        "Grows from one cell through random frontier cells; radial texture.",
        |s, t| {
            braided(
                s,
                Prim::new(s.seed)
                    .with_slot_weights(bias(s))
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
            let side = world.chunk_tiles() as i64;
            let mut window = world.window(
                uint(s, 1) as i64 * side,
                uint(s, 2) as i64 * side,
                s.width,
                s.height,
            );
            window.place_walls();

            Map::Dungeon(window)
        },
    },
    Generator {
        id: "land-use",
        name: "Land-use growth",
        description: "A village grows into a zoned town: road agents branch streets, developers pick lots.",
        category: Category::City,
        default_size: (80, 60),
        params: &[int("ticks", "Ticks", 0, 200, 60)],
        build: |s, _| {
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
        description: "Ruins dug by Langton's ants: blobs of pillars and rubble.",
        category: Category::Dungeon,
        default_size: (80, 50),
        params: &[
            choice("rule", "Rule", &ANT_RULES, 0),
            int("ants", "Ants", 1, 12, 5),
            int("steps", "Steps per ant", 1_000, 40_000, 15_000),
        ],
        build: |s, _| {
            Map::Dungeon(
                AntCaves::new(s.seed)
                    .with_rule(ANT_RULES[uint(s, 0)])
                    .with_ants(uint(s, 1))
                    .with_steps(uint(s, 2))
                    .generate(s.width, s.height),
            )
        },
    },
    Generator {
        id: "reaction-diffusion",
        name: "Reaction-diffusion",
        description: "Gray-Scott stripes as walls: an organic, fingerprint-like labyrinth.",
        category: Category::Dungeon,
        default_size: (80, 50),
        params: &[
            int("steps", "Steps", 200, 6_000, 3_000),
            float("feed", "Feed rate", 0.02, 0.06, 0.029),
            float("kill", "Kill rate", 0.05, 0.07, 0.057),
        ],
        build: |s, _| {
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
        description: "Walkers stick to a growing cave, which branches like coral.",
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
        description: "Branches grow towards scattered attractors, like roots or rivers.",
        category: Category::Dungeon,
        default_size: (80, 50),
        params: &[
            int("attractors", "Attractors", 10, 2000, 300),
            int("trunk", "Trunk width", 1, 5, 2),
        ],
        build: |s, t| {
            Map::Dungeon(
                SpaceColonization::new(s.seed)
                    .with_count(uint(s, 0))
                    .with_trunk(uint(s, 1))
                    .generate_with(s.width, s.height, t),
            )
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
        description: "Overlapping WFC from a 6 × 6 sample evolved to hit a floor share in one region.",
        category: Category::Dungeon,
        default_size: (40, 24),
        params: &[
            float("open", "Floor share", 0.3, 0.8, 0.55),
            int("evaluations", "Evaluations", 1, 600, 150),
        ],
        build: |s, _| Map::Dungeon(evolved_wfc(s)),
    },
    #[cfg(feature = "evolve")]
    Generator {
        id: "repaired-caves",
        name: "Repaired caves",
        description: "Cellular-automaton caves joined by evolved repair: tunnel or fill, whichever edits fewer tiles.",
        category: Category::Dungeon,
        default_size: (64, 40),
        params: &[
            float("density", "Rock density", 0.35, 0.6, 0.47),
            int("evaluations", "Evaluations", 0, 10_000, 1_500),
        ],
        build: |s, _| Map::Dungeon(repaired_caves(s)),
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
        description: "Road networks from a MAP-Elites archive, picked by how many roads can close without cutting anyone off.",
        category: Category::City,
        default_size: (72, 48),
        params: &[
            float("redundancy", "Redundancy", 0.0, 1.0, 0.5),
            int("evaluations", "Evaluations", 50, 5_000, 1_000),
        ],
        build: |s, _| Map::City(elite_lanes(s)),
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
    let mut caves = DungeonGrid::new(width, height);
    for cell in (0..width * height).filter(|&c| !rock.is_alive(c)) {
        let (x, y) = (cell % width, cell / width);
        if x > 0 && y > 0 && x + 1 < width && y + 1 < height {
            caves.set(GridCoord2D::new(x, y), TileType::Floor);
        }
    }

    caves.place_walls();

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
    let mut grid = DungeonGrid::new(settings.width, settings.height);
    for (y, row) in best.output.iter().enumerate() {
        for (x, tile) in row.chars().enumerate() {
            if tile == '.' {
                grid.set(GridCoord2D::new(x, y), TileType::Floor);
            }
        }
    }

    grid.place_walls();

    grid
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
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map_or_else(
            || CityGrid::new(settings.width, settings.height),
            |e| e.city,
        )
}
