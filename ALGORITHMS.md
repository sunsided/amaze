# Algorithms in `amaze`

This document lists the generation, analysis and solving algorithms in the `amaze` crate:
topologies, maze generators, post-processing, dungeon, cave and city generators,
constraint-based generation, analysis, solvers and the optional integrations with the
planning crates. Each entry names the Rust type, how it works, the topologies it runs on
and, where it applies, the cargo feature that enables it.

Three groups of algorithms are reachable from the front ends. The generators in the
registry (the table below) run in the GUI and through `amaze-cli list` and `movingai`;
registered mazes also run through `amaze-cli gen` and `range`, and registered dungeons and
caves through `gen-dungeon`. The grid-specific maze generators (`*4`, `*6`) and the walk
and chambers dungeons (`DungeonWalkGenerator`, `RoomCorridorGenerator`) run through the
classic names of `amaze-cli gen` and `gen-dungeon` and the GUI's classic maze and dungeon
choices. Everything else is library API only: generators on topologies other than the
square grid (hexagonal, polar, layered and the rest), `labyrinth::classical` (a polar
grid), `LiveOriginShift` (the registry's `origin-shift` runs the same algorithm to its
end), single-run `wfc::Wfc` (the registry's `block-synthesis` runs it block by block), and
the analysis, post-processing, solving and search algorithms.

## Generators at a glance

Every generator in the registry, as the GUI's browser and `amaze-cli list` show it. A test
generates this table from the registry and fails when the two drift apart; after adding or
renaming a generator, run `UPDATE_ALGORITHMS=1 cargo test -p amaze --all-features
algorithms_md` to rewrite it. Elite Lanes, Mission elites and the other quality-diversity
entries need the `evolve` feature; the circuit board needs `circuit`, routed rooms
`routing` and the RRT caves and roads `rrt`. The GUI enables all four by default (its
`all-generators` feature). `amaze-cli` enables none of them, so `amaze-cli list` omits
those rows.

<!-- registry:start -->
| Generator | Id | Kind | What it does |
| --- | --- | --- | --- |
| Recursive backtracker | `recursive-backtracker` | Maze | Long winding corridors with few dead ends. |
| Wilson | `wilson` | Maze | A uniform spanning tree from loop-erased random walks. |
| Aldous-Broder | `aldous-broder` | Maze | A uniform spanning tree from one random walk. |
| Reverse Aldous-Broder | `reverse-aldous-broder` | Maze | A uniform spanning tree that finishes faster than Aldous-Broder. |
| Fast-forward Aldous-Broder | `fast-forward-aldous-broder` | Maze | Aldous-Broder that jumps straight to the next new cell once its walk dawdles; at most 64 × 64. |
| Houston | `houston` | Maze | Aldous-Broder until a third is visited, then Wilson. |
| Kruskal | `kruskal` | Maze | Joins random walls between separate regions; many short dead ends. |
| Prim | `prim` | Maze | Grows from one cell through random frontier cells; radial texture; at most 128 × 128 with a direction bias. |
| True Prim | `true-prim` | Maze | Prim over random edge weights; even more short dead ends. |
| Hunt and kill | `hunt-and-kill` | Maze | Random walks that restart beside the carved area; long passages. |
| Recursive division | `recursive-division` | Maze | Splits open space with walls that each have one door; long straight walls. |
| Blobby division | `blobby-division` | Maze | Recursive division along organic region borders. |
| Growing tree with selector | `growing-tree-selector` | Maze | Growing tree whose next cell is the newest, oldest, a random one or a mix; from backtracker to Prim texture. |
| Weighted Kruskal | `weighted-kruskal` | Maze | Kruskal over weighted walls: passages flow in one direction or swirl with noise. |
| Origin Shift | `origin-shift` | Maze | Moves the root of a rooted tree around; the maze stays perfect after every shift. |
| Fractal maze | `fractal-maze` | Maze | Every cell of a small maze holds another, levels deep, up to the map size. |
| Maze around rooms | `room-maze` | Maze | Open rooms first, a backtracker maze around them, doors joining both. |
| Unicursal labyrinth | `unicursal-labyrinth` | Maze | A maze of half the size doubled so one path runs along both sides of every passage. |
| Block synthesis | `block-synthesis` | Maze | Tiled WFC with the 16 road pieces, solved in overlapping blocks; roads need not connect; at most 64 × 64. |
| Sketch path | `sketch-path` | Maze | A chiseled path from start to goal through the blocks of a fixed 8 × 7 winding sketch, scaled to the largest size that fits. |
| BSP dungeon | `bsp-dungeon` | Dungeon or cave | Splits the map into leaves, puts a room in each and joins siblings. |
| Rooms and mazes | `rooms-and-mazes` | Dungeon or cave | Rooms first, a maze in the gaps, doors between them, dead ends removed. |
| Room accretion | `room-accretion` | Dungeon or cave | Rooms and caves grown onto each other door by door, with loops and lakes. |
| Cathedral | `cathedral` | Dungeon or cave | Nested splits into halls and side rooms, like early action RPG churches. |
| Cellular caves | `caves` | Dungeon or cave | Random noise smoothed by the 4-5 rule into connected caverns. |
| Infinite maze | `infinite-maze` | Dungeon or cave | An endless maze whose chunks are generated independently and always fit. |
| Land-use growth | `land-use` | City | A village grows into a zoned town: road agents branch streets, developers pick lots; at most 200 × 200. |
| Ant caves | `ant-caves` | Dungeon or cave | Ruins dug by Langton's ants: blobs of pillars and rubble; at most 128 × 128. |
| Reaction-diffusion | `reaction-diffusion` | Dungeon or cave | Gray-Scott stripes as walls: an organic, fingerprint-like labyrinth; at most 80 × 80. |
| Noise caves | `noise-caves` | Dungeon or cave | Coherent noise cut at a threshold, then joined into one cave. |
| Islands | `islands` | Dungeon or cave | Islands with bays in open water, stamped from circles that add or erase land. |
| Drunkard's walk | `drunkards-walk` | Dungeon or cave | Random walkers dig until enough of the map is floor. |
| Diffusion-limited aggregation | `dla` | Dungeon or cave | Walkers stick to a growing cave, which branches like coral; at most 128 × 128. |
| Voronoi hive | `voronoi-hive` | Dungeon or cave | Voronoi cells become rooms, with doors along a spanning tree and some loops. |
| Tunnelers | `tunnelers` | Dungeon or cave | Agents dig corridors, turn, branch and drop rooms as they go. |
| Space colonization | `space-colonization` | Dungeon or cave | Branches grow towards scattered attractors, like roots or rivers; at most 96 × 96. |
| TinyKeep | `tinykeep` | Dungeon or cave | Rooms scattered in a disc and pushed apart, the large ones joined along a Delaunay tree; sized by its rooms. |
| Grid dungeon | `grid-dungeon` | Dungeon or cave | One room or junction per macro cell, joined where a Wilson maze over the cells has passages. |
| Cyclic dungeon | `cyclic-dungeon` | Dungeon or cave | Rooms on cycles grown by rewrite rules, with locked shortcuts and the goal behind a lock. |
| Gauntlet | `gauntlet` | Dungeon or cave | Wide rooms strung along one winding course without branches, one-way or looped. |
| Template level | `template-level` | Dungeon or cave | A path of 10 × 8 template rooms from top to bottom row, Spelunky style. |
| Automaton maze | `automaton-maze` | Dungeon or cave | Life-like rules grow maze walls from random noise, then the fewest walls that join every region are removed. |
| Overlapping WFC | `overlapping-wfc` | Dungeon or cave | Wave Function Collapse that copies the N × N patterns of a small room or cave sample; at most 128 × 128. |
| Rewrite rules | `rewrite-rules` | Dungeon or cave | MarkovJunior-style pattern rules rewrite rock into a maze or a blob until none applies; at most 64 × 64. |
| Chiseled path | `chiseled-path` | Dungeon or cave | Closes random cells while the corners stay joined, leaving one path that never touches itself; at most 64 × 64. |
| Block city | `block-city` | City | Splits the map into blocks along roads, widest first, into a grid city. |
| Light cycles | `light-cycles` | City | Riders leave trails that never run side by side; a circuit-like network. |
| Road growth | `road-growth` | City | Highways and streets grow segment by segment and snap to crossings. |
| Tensor streets | `tensor-streets` | City | Streets follow a field blended from grids and radial patterns. |
| Medieval town | `medieval-town` | City | Voronoi wards inside a wall with gates, farmland outside. |
| Evolved WFC | `evolved-wfc` | Dungeon or cave | Overlapping WFC from a 6 × 6 sample evolved to hit a floor share in one region; at most 40 × 40. |
| Repaired caves | `repaired-caves` | Dungeon or cave | Cellular-automaton caves joined by evolved repair: tunnel or fill, whichever edits fewer tiles; at most 64 × 64. |
| Mission elites | `mission-elites` | Dungeon or cave | Lock-and-key dungeons from a MAP-Elites archive, picked by locks and linearity. |
| Elite lanes | `elite-lanes` | City | Road networks from a MAP-Elites archive, picked by how many roads can close without cutting anyone off; at most 72 × 72. |
| Circuit board | `circuit-board` | City | Chips with pads joined by routed traces, like a printed circuit board. |
| Routed rooms | `routed-rooms` | Dungeon or cave | Rooms whose corridors are routed all at once, so they bend rarely and keep apart. |
| RRT caves | `rrt-caves` | Dungeon or cave | A rapidly-exploring random tree from the middle, carved as tunnels that widen towards the trunk. |
| RRT roads | `rrt-roads` | City | A rapidly-exploring random tree drawn as roads: arterials on the trunk, alleys on the twigs. |
<!-- registry:end -->

## Topologies

Generic generators work on any `Topology` (cells with numbered neighbour slots) and carve into a `PassageGrid`. All topologies below are always built; none needs a cargo feature.

- `SquareTopology`: 4-connected squares; converts to and from `Wall4Grid`.
- `HexTopology`: 6-connected pointy-top hexagons in axial coordinates; converts to and from `Wall6Grid`.
- `Square8Topology`: 8-connected squares with diagonal passages (Pullen's "zeta" mazes). Two diagonals through the same corner never both open (`Topology::crossing`).
- `OctagonSquareTopology`: truncated square tiling (Pullen's "upsilon" mazes); octagons with 8 neighbours alternate with 45°-rotated squares with 4.
- `TriangleTopology`: equilateral triangles alternating up and down (Pullen's "delta" mazes), 3 neighbours each.
- `PolarTopology`: concentric rings around a centre cell, subdivided to keep cells square-ish (Pullen's "theta" mazes, Buck ch. 7). `PolarTopology::uniform` keeps the same number of cells in every ring.
- `CairoTopology`: Cairo pentagonal tiling, 5 neighbours per cell, one equilateral pentagon per interior edge of a square lattice.
- `CubeTopology`: the six faces of a cube, `n × n` cells each, drawn as a cross-shaped net; passages fold over the twelve edges, so every cell has four neighbours and the maze has no boundary ([Buck, *Mazes for Programmers*, ch. 14](https://pragprog.com/titles/jbmaze/mazes-for-programmers/)).
- `HyperbolicTopology`: the regular `{p, q}` tiling of the hyperbolic plane (for example `{7, 3}` heptagons), a given number of rings around a centre cell, drawn in the Poincaré disk. Cells are the central polygon moved by Möbius maps and told apart by their centres on the hyperboloid, so a maze branches like a tree towards the rim. A bounded region does not need the tree-structure addressing of Celińska-Kopczyńska and Kopczyński (arXiv 2111.12040), which unbounded worlds use.
- `WrappedSquareTopology`: square grid with per-axis `Wrap` (bounded, periodic, twisted): torus, Möbius strip, Klein bottle.
- `Portals<T>`: extra two-way links between distant cells of any topology.
- `Masked<T>`: keeps a subset of another topology's cells, for example from an ASCII picture (`Masked::from_ascii`). Disconnected masks get one perfect maze per component (`component_labels` finds them).
- `Layered<T>`: stacks levels of any topology with up/down passages (3D mazes, multi-floor dungeons; Buck ch. 13).
- `WeaveTopology`: square grid whose passages may tunnel under straight corridors (Buck's weave mazes); `Topology::permits` keeps every crossing clean.
- `MeshTopology`: any polygon mesh, faces as cells. `MeshTopology::townscaper` builds an organic all-quad grid (triangle lattice, random merges, subdivision, relaxation; after Stålberg and Sylves).
- `MeshTopology::penrose`: a patch of the Penrose rhombus tiling (P3), thick and thin rhombi that never repeat, from repeated golden-ratio deflation of Robinson triangles; halves that meet across their cut join into rhombi. Any generator carves aperiodic mazes on it.

## Maze generators

### Generic generators

These implement `MazeGenerator` and run on any topology above. They report their progress as `CellStep` events to a `CellVisitor` (`generate_with`). They are always built and need no cargo feature. The registry offers all of them on square grids except `LiveOriginShift`; other topologies are reached through the library.

- `RecursiveBacktracker`, `GrowingTree<S>`, `Kruskal`, `Prim`, `HuntAndKill`: the classic spanning-tree generators. The recursive backtracker gives long winding corridors with few dead ends; Kruskal and Prim give many short dead ends; hunt and kill gives long passages. `GrowingTree` picks its active cell with a `CellSelector` (`NewestCell` behaves like the backtracker, `RandomCell` like Prim, `MixedCell` blends them; `OldestCell` takes the oldest active cell).
- `Wilson`, `AldousBroder`: uniform spanning trees, from loop-erased random walks and from one random walk.
- `Houston`: Aldous-Broder for the first third, then Wilson; faster than either alone and close to, but not exactly, uniform (Buck ch. 4).
- `ReverseAldousBroder`: keeps each cell's last exit instead of its first entry; also uniform (Hu, Lyons and Tang, arXiv 1907.10196).
- `FastForwardAldousBroder`: once the walk dawdles, draws its next first entry directly from a Laplacian solve over the carved cells; uniform up to solver tolerance, but slower than Aldous-Broder and Wilson on grids and simple bottleneck graphs (Tam, Dunson and Duan, arXiv 2405.03096).
- `TruePrim`, `WeightedKruskal`: minimum spanning trees over `EdgeWeights` (uniform, directional bias for "rivers", smooth value noise for swirls).
- `SlotWeights` on `RecursiveBacktracker`, `GrowingTree`, `HuntAndKill`, `Prim` and `Kruskal`: relative weights for east–west, north–south and between-layer passages, applied to every random neighbour or edge choice. A weight of 0 means "only when nothing else is left", so mazes stay perfect; equal weights reproduce the unweighted maze for the same seed. With layer weight 0, Prim and Kruskal join `n` floors with `n - 1` stairs. Wilson and Aldous-Broder keep uniform spanning trees and take no weights.
- `RecursiveDivision`: straight walls with one gap through cell centres, TRON look ([Pullen](https://www.astrolog.org/labyrnth/algrithm.htm)). It is the classic algorithm on `SquareTopology` and a close analogue on other grids; where a wall splits a side into several pieces, each piece gets its own gap.
- `BlobbyDivision`: regions split by two growing random seeds ([Buck](https://weblog.jamisbuck.org/2015/1/15/better-recursive-division-algorithm.html)); no straight-line artefacts, and it works on masks and irregular grids. Both divisions take an optional room size that leaves small regions open.
- `OriginShift`: CaptainLuma's origin shift; moving a tree's root keeps the maze perfect after every step, and `LiveOriginShift` animates a maze that keeps changing (each `Shift` opens one passage and closes one).

On grids with crossing diagonals, Wilson, Aldous-Broder and Reverse Aldous-Broder are no longer exactly uniform. On topologies with several connected components, every generator carves a spanning forest: one perfect maze per component.

### Mazes with rooms

`RoomMaze` (any topology): rooms (disjoint cell sets; `place_rooms` scatters rectangles with a one-cell gap on square grids) are masked out, any generator fills the rest, rooms open inside, and doors join rooms and maze Kruskal-style, opening exactly the doors needed to connect everything (one per room when the maze between rooms is in one piece, more when rooms split it) plus optional extra doors for loops.

### Fractal mazes

`FractalMaze` (square): a `block`×`block` maze whose cells each hold a smaller maze, `levels` times over; every coarse passage becomes one random passage between the two sub-mazes, so every level is perfect and zooming out shows the coarser ones ([Pullen](https://www.astrolog.org/labyrnth/algrithm.htm)). Any generator makes the blocks.

### Labyrinths

`labyrinth::unicursal` doubles a perfect square maze and follows both sides of every passage, giving one closed path through every cell ([Pullen](https://www.astrolog.org/labyrnth/algrithm.htm)). `labyrinth::classical` lays out the seven-circuit Cretan labyrinth (circuit order 3-2-1-4-7-6-5, then the centre) on a uniform polar grid (`PolarTopology::uniform`).

### Cellular automata

`automaton::CellularAutomaton` (any topology): life-like B/S rules on cells that are walls (alive) or floor (dead). `Rule::MAZE` (`B3/S12345`) and `Rule::MAZECTRIC` (`B3/S1234`) grow corridors from random noise ([LifeWiki](https://conwaylife.com/wiki/OCA:Maze)), `Rule::CAVE` (`B678/S345678`) smooths noise into caves; any rule parses from B/S notation. The Moore neighbourhood comes from `Square8Topology`. `connect_open_regions` carves the fewest walls that join all floor regions (0-1 BFS), so the result is connected but not perfect; `keep_largest_open_region` fills all but the largest instead.

### Infinite mazes

`infinite::InfiniteMaze` (square, registry id `infinite-maze`): an endless maze in square chunks, each a function of the seed and its own coordinates only, after the locality condition of Najafgholizadeh and Afsharchi (arXiv 2611.01048). Inside a chunk the cells form a Wilson spanning tree; each east and south edge gets exactly one door, at a place hashed from the seed and that edge, so neighbouring chunks agree without seeing each other. Every chunk is connected and joined to all four neighbours, so the world is one region; `window` cuts any rectangle out of it, at any coordinates. A few tree passages move so that no crossing looks like a swastika. Each chunk decides this alone, counting corridors that leave through a door as turning either way, so overlapping windows still agree.

### Grid-specific generators

These build a `Wall4Grid` (square) or `Wall6Grid` (hexagonal) directly and report `GenerationStep` or `HexGenerationStep` events. The ones marked "delegates" run the generic generator above through an adapter. The classic names of `amaze-cli gen` and the GUI's classic maze list use these types.

- `RecursiveBacktracker4`: depth-first style, long corridors (delegates).
- `GrowingTree4<S>`: configurable frontier selector (`NewestCell`, `OldestCell`, `RandomCell`, `MixedCell`) (delegates).
- `Kruskal4`: randomized spanning tree generation with union-find (delegates).
- `Eller4`: row-by-row generation with `O(width)` memory.
- `Wilson4`: unbiased loop-erased random walk spanning tree (delegates).
- `HuntAndKill4`: walk until dead end, then hunt next viable seed (delegates).
- `Sidewinder4`: fast horizontal runs with periodic northward links.
- `BinaryTree4`: very fast directional-bias algorithm.
- `AldousBroder4`: uniform spanning trees by random walk (delegates).
- `Houston4`: Aldous-Broder then Wilson hybrid (delegates).
- `Prim4`: randomized Prim's algorithm with many short corridors and branches (delegates).
- `RecursiveBacktracker6`, `GrowingTree6<S>`, `AldousBroder6`: the hexagonal counterparts (delegate). They need the `generators-hex` feature (or one of `generator-hex-recursive-backtracker`, `generator-hex-growing-tree`, `generator-hex-aldous-broder`).

## Post-processing

The `postprocess` functions work on a `PassageGrid` of any topology and are seeded:

- `braid`: opens each dead end with probability p, preferring dead-end neighbours; reports dead ends before and after (`BraidReport`).
- `sparsify`: fills dead ends round by round until a share of the cells is solid (Rooms and Mazes style sparse corridors).
- `add_loops`: reopens walls between open cells, at random (`LoopRule::Random`) or only when the two sides are more than `min_detour` passages apart (`LoopRule::Shortcut`, Brogue's rule).

Rooms in a maze come from `RoomMaze` (see [Mazes with rooms](#mazes-with-rooms)). Dungeon tiles have their own passes: `Furnisher`, `decorate` with `Prefab`, and the `FixUp` passes of `Cathedral` (see [Dungeon content](#dungeon-content)).

## Dungeon generators

Dungeon generators build a `DungeonGrid` of square tiles (`TileType`: empty, floor, wall or water). Most report their progress as `DungeonGenerationStep` events to a `DungeonGenerationVisitor` (`generate_with` or `generate_steps`). None needs a cargo feature except `RoutedRooms` (`routing`). `DungeonWalkGenerator` and `RoomCorridorGenerator` are reached through `amaze-cli gen-dungeon` and the GUI's dungeon choices; the rest are in the registry. The registry's `cyclic-dungeon` keeps only the tiles of a `CyclicLayout`, not its locks and keys.

### Walk dungeons

`DungeonWalkGenerator` implements the walk-based dungeon types of `DungeonType` (Unity-style, with Unity parity for its random ranges). It uses a deterministic seeded RNG for reproducible results, places an exit marker at the last accepted floor position, puts walls around every floor tile, and computes edge masks for rendering. Select a type in the CLI with `amaze-cli gen-dungeon --type`.

- **Caverns**: random walk with unconstrained step direction and distance, creating organic, cave-like structures. The walk continues until the target floor count is reached, and the exit is placed at the last walker position.
- **Rooms**: random walk with room stamping at regular intervals. Walk lengths are 9-17 steps (Unity parity: `Random.Range(9, 18)` → 9..=17), room half-sizes 1-4 (Unity parity: `Random.Range(1, 5)` → 1..=4), and rooms are stamped as `(2w+1)x(2h+1)` rectangles, creating distinct chambers connected by corridors.
- **Winding**: the Rooms walk with probabilistic room suppression. A roll in 0..100 creates a room when `roll > winding_probability` (0-99, default 50), so higher values (for example 80) give hallway-dominant layouts and lower values (for example 20) room-heavy ones.
- **Chambers**: produced by `RoomCorridorGenerator`, not by the walk (see below).

### Chambers

`RoomCorridorGenerator` places rooms first, with collision checks and backtracking, and joins them with corridors rather than carving a random walk. It is the only dungeon generator that also returns the room connectivity graph (`Room4List`, from `generate_with_graph`). Select it in the CLI with `gen-dungeon --type chambers`; the walk-based `rooms` type (`DungeonWalkGenerator`) instead stamps rooms during a random walk.

### Rooms and mazes

`RoomsAndMazes` (Bob Nystrom, [Rooms and Mazes](https://journal.stuffwithstuff.com/2014/12/21/rooms-and-mazes/)): rooms scattered with a gap, a winding recursive-backtracker maze between them, doors chosen Kruskal-style plus a few extra for loops, then every dead end removed. Works in maze cells (`RoomMaze`, `sparsify`) and draws the result as tiles (`tiles_from_passages`: cells on odd coordinates, walls between, rooms without pillars). The exit is the floor farthest from the first room. Crossings that look like a swastika are rewritten as in [routed rooms](#routed-rooms); the registry entry `automaton-maze` does the same.

### BSP

`BspDungeon` ([RogueBasin](https://www.roguebasin.com/index.php/Basic_BSP_Dungeon_generation)): splits the map across its longer side until leaves reach the minimum size, places a room with a wall margin in every leaf, joins the two halves of every split with an L-shaped corridor between their closest rooms (bottom-up, so the whole map connects), then removes corridor stubs.

### Grid-based

`GridDungeon` ([RogueBasin](https://roguebasin.com/index.php/Grid_Based_Dungeon_Generator)): the map is split into macro cells; a maze from any generator over the macro grid (plus optional extra links) decides which neighbouring cells connect; each cell holds a room (with a set probability) or a corridor junction, joined by L-shaped corridors. Floors no room reaches and corridor stubs are removed.

### Room accretion

`RoomAccretion` ([RogueBasin](https://www.roguebasin.com/index.php/Dungeon-Building_Algorithm), shapes and passes after [Brogue](https://anderoonies.github.io/2020/03/17/brogue-generation.html)): starts with a room in the middle and repeatedly attaches a random `RoomShape` (rectangle, cross, circle, cave blob from the cellular automaton) through a one-tile door in a straight wall, keeping it only where it fits with a wall all round. Then loops open walls between floors whose walk around exceeds a minimum detour, and lakes (`TileType::Water`) flood blobs of floor unless they would split the map or drown more than a tenth of it.

### TinyKeep

`TinyKeep` (after Phi Dinh's TinyKeep): scatters rooms of random size in a disc, pushes overlapping rooms apart until a wall separates every pair, picks rooms at least 1.25 times the mean size as main rooms, joins them along the minimum spanning tree of their centres plus a share (15 % by default) of the remaining Delaunay edges (Bowyer-Watson, built in), and keeps the smaller rooms the corridors pass through. The map is sized to fit.

### Routed rooms

`RoutedRooms` (feature `routing`) uses [`connector-routing`](https://sunsided.github.io/planning-and-search/crates/connector-routing/): rooms are scattered with space between them, a minimum spanning tree over their centres plus a share of the remaining Delaunay edges picks which rooms to join, and all corridors are routed at once as orthogonal paths around the rooms, with negotiated congestion (rip-up and reroute) and nudging that keeps corridors at least one wall apart. Corridors bend rarely, avoid each other and never cut through a room; each leaves its room through a door on the wall that faces the room it joins. Crossings whose four arms all turn the same way within eight tiles look like a swastika, so they are rewritten, always the same way for the same map: the shortest arm that can go without cutting the map apart is filled in, or else the crossing becomes a small room.

### Tunnelers

`Tunnelers` (after [Josh Ge's Cogmind generator](https://www.gridsagegames.com/blog/2014/06/mapgen-tunneling-algorithm/)): agents dig straight corridors 3 or 1 tiles wide, turn now and then, spawn child tunnelers sideways with half their remaining lifetime, and attach rooms to the corridor's side. Digging stops when all agents are spent or a share of the map is floor. Every dug tile touches earlier digging, so the map is connected.

### Cyclic dungeons

`CyclicDungeon` (after [Boris the Brave on Unexplored](https://www.boristhebrave.com/2021/04/10/dungeon-generation-in-unexplored/) and Joris Dormans' mission graphs): a mission graph grows on a grid of macro cells, starting from one cycle through the entrance. Rewrite rules extend a cycle with a detour, add a locked shortcut beside a detour, or hang a dead-end room off a room. The goal room is attached behind a lock far from the entrance, and each key is placed in a room reachable with the keys of lower-numbered locks only, so the puzzle is always solvable. Each macro cell then gets a room and each link a corridor whose door lies on the cell boundary, the one tile where it crosses. The result, `CyclicLayout`, carries the rooms, the locked doors (`LockedDoor`) and the key rooms.

### Gauntlets

`Gauntlet` strings wide rooms along a single winding course, without branches, dead ends or shortcuts. `Course::OneWay` runs between opposite ends of the map's longer side and puts the exit at its end; `Course::Loop` leads back to its start and has no exit. The route starts as a plain path or ring over a coarse grid, and random detours then replace one step by three until the wanted share of the free cells is covered. Each cell gets a room around a square as wide as the course, sometimes with cut corners, and straight passages join the squares of neighbouring cells. A square of the minimum width fits through the whole course, and no room side exceeds twice that width plus two. Minimum width and winding are parameters.

### Template-path levels

`TemplateLevel` (after Derek Yu's Spelunky, as explained by [Darius Kazemi](http://tinysubversions.com/spelunkyGen/)): a grid of 10 × 8 rooms (4 × 4 by default) and a solution path that starts in the top row, runs left or right, and drops a row with chance 1/5 or at the edge until it leaves the bottom row. Each room gets an ASCII template whose exit markers cover the sides it needs; rooms off the path open random sides. Random chunks turn solid only where the room stays connected, and floors the entrance cannot reach are removed.

### Cathedral

`Cathedral` (after [Boris the Brave on Diablo 1](https://www.boristhebrave.com/2019/07/14/dungeon-generation-in-diablo-1/)): a central room, or with a coin flip a spine of three rooms joined by a three-tile hall, then rooms bud off every room's sides, each generation on the other axis, kept where they fit behind a one-tile wall with a door in its middle. Composable `FixUp` passes reshape the result: `Pillars` raises pillar grids in large rooms, `FillNooks` smooths notches in walls; both keep every floor reachable.

### Voronoi hive

`VoronoiHive` ([Wolverson](https://bfnightly.bracketproductions.com/chapter_33.html)): every tile belongs to its nearest seed under a `Distance` (Euclidean, Manhattan or Chebyshev, each with its own cell shapes), a one-tile wall runs along every cell boundary, and doors join neighbouring floor regions along a random spanning tree plus a share of extra doors for loops. Doors join regions rather than seeds, since ties can split a cell into pieces.

## Cave generators

Cave generators also build a `DungeonGrid` of square tiles; the registry lists them as "Dungeon or cave". None needs a cargo feature. `RrtNetwork` (feature `rrt`) builds either a cave `DungeonGrid` or a road `CityGrid`; it is
described under [Integrations](#integrations).

### Cellular-automaton caves

`CaveDungeon` ([RogueBasin](https://www.roguebasin.com/index.php/Cellular_Automata_Method_for_Generating_Random_Cave-Like_Levels), [Wolverson](https://bfnightly.bracketproductions.com/chapter_27.html)): random fill (45 % by default), then smoothing over the eight neighbours with the 4-5 rule (`Rule::FOUR_FIVE`, `B5678/S45678` with walls alive) while the ring of tiles just inside the map's border stays solid, then `CaveRepair::Connect` tunnels through the fewest walls between regions or `CaveRepair::KeepLargest` fills all but the largest. Fill, generations, rule and repair are parameters. The same rule and repairs (`connect_open_regions`, `keep_largest_open_region`) work on `CellularAutomaton` over any topology, hexagons included.

### Drunkard's walk variants

`DrunkardsWalk` ([Wolverson](https://bfnightly.bracketproductions.com/chapter_28.html)): walkers stagger in random edge directions for a set lifetime, digging a square brush and its mirror images, until a share of the map is floor; floors the start cannot reach are removed. Walkers start in the centre (`Spawn::Centre`) or on random dug floor (`Spawn::RandomFloor`), and `Symmetry` mirrors horizontally, vertically or both. Presets reproduce Wolverson's variants: `new` (open area), `open_halls`, `winding_passages`, `fat_passages` and `fearful_symmetry`. The Unity-style `DungeonWalkGenerator` stays as it is.

### Diffusion-limited aggregation

`DiffusionLimitedAggregation` ([Wolverson](https://bfnightly.bracketproductions.com/chapter_30.html)): a small plus-shaped seed cave grows where walkers meet it, giving coral-like branches. `Aggregation::WalkInwards` walkers start anywhere and stick when they bump into the cave, `WalkOutwards` walkers leave the cave from its centre and dig the first tile outside, and `CentralAttractor` walkers head straight for the centre. Brush size, `Symmetry` and floor share are parameters; `insectoid` is Wolverson's mirrored central-attractor preset.

### Noise caves

`NoiseCaves` over the in-crate `noise::Noise` (seeded Perlin, simplex and Worley noise with fractal octaves, no dependency): tiles above a threshold become floor, optionally after a domain warp that swirls the shapes, then the open regions are joined (`CaveRepair::Connect`) or reduced to the largest (`KeepLargest`) with the cellular automaton's region repair. `NoiseKind::Perlin` and `Simplex` give blobby caves; `WorleyEdges` thresholds `F2 − F1` into open cells with walls along their borders. Frequency, octaves, threshold and warp are parameters.

### Islands

`Islands` draws an archipelago, with land as floor and the rest as water. Boxes of random size are scattered at least three tiles apart until the land budget is spent or no more fit. Each box is filled with random circles and a few rectangles; one stamp in five erases land instead, may lie partly outside the box, and so bites bays into the coast. Only the largest connected region of each box stays. Islands are not connected to each other. The mean island size and the minimum water share are parameters. The technique is that of the random maps in [Unknown Horizons](https://github.com/unknown-horizons/unknown-horizons); the code is new.

### Ant caves

`AntCaves`: Langton's ant and its many-coloured relatives (rules such as `RL`, `LLRR`, `RLR`) walk from random places, turning by the colour of each tile and moving it on to the next colour. Tiles left in any colour but the first become floor, so the caves are blobs of pillars and rubble; tunnels through the fewest walls join them.

### Reaction-diffusion labyrinths

`ReactionDiffusion`: the Gray-Scott system (Pearson, 1993) integrated on a torus from random specks, at feed 0.029 and kill 0.057 where it settles into winding stripes (the labyrinthine patterns of Hagberg and Meron, arXiv patt-sol/9401002). Stripes become walls, the gaps a fingerprint-like cave, joined by tunnels through the fewest walls. Diffusion is scaled down so stripes are three to four tiles wide.

### Space colonization

`SpaceColonization` ([Runions et al. 2007](https://algorithmicbotany.org/papers/colonization.egwnp2007.html)): a tree grows from the bottom centre towards scattered attractors (`Attractors::Uniform` or noise-weighted). Each attractor pulls its nearest node within the influence radius, each pulled node grows one tile along its mean pull, and attractors within the kill radius are consumed. Branches are rasterised as 4-connected lines with a brush that is widest at the trunk and thins with the square root of the leaves below, giving river deltas, root caves or village paths.

## Dungeon content

These passes work on any finished `DungeonGrid` (and, for zones, on any topology).

### Furnishing

`Furnisher` (the content step of [Green, Khalifa et al., *Two-step Constructive Approaches for Dungeon Generation*](https://arxiv.org/abs/1906.04660)): places entities (`Entity`, returned as a `Placement`) in any finished layout. Start and goal are the ends of a longest shortest walk (double breadth-first sweep). Locks go on chokepoints that separate start from goal (articulation points on the main walk that no loop bypasses), spread evenly, and each key lies as far from the start as possible in the part reachable with the earlier keys, so the dungeon can always be completed. Rewards fill the dead ends farthest from the main walk; enemies go to random tiles away from the start and from each other.

### Prefabs

`Prefab` and `decorate` (after [Josh Ge's map prefabs](https://www.gridsagegames.com/blog/2017/01/map-prefabs-in-depth/)): hand-made ASCII pieces (`#` wall, `.` floor, `~` water, `?` or space a wildcard) are stamped into a finished dungeon in any of their up to eight rotations and mirror images. A prefab fits where every non-wildcard tile lands on floor other than the exit; a stamp that would split the floor apart is undone, so the dungeon stays connected.

### Zones

`zones::partition` splits any connected topology, such as a dungeon's floor under `Masked`, into connected zones of nearly equal size for biomes, difficulty bands or lock-and-key areas. It cuts balanced subtrees off a uniform spanning tree and redraws the tree when no balanced cut exists (Cannon, Duchin, Randall and Rule, *Spanning Trees and Redistricting*, arXiv 2210.01401). Balanced cuts grow rare with many zones and tight tolerances: 8 zones within 5 % on 100 × 80 cells take about 0.15 s, 12 zones within 2 % fail.

### Autotiling

The `dungeon::autotile` module gives tile renderers neighbour masks. `DungeonGrid::neighbour_mask4` returns an index into a 16-tile set. `DungeonGrid::neighbour_mask8` has 256 values, but a corner only matters when both edges next to it match, so `blob_mask` reduces it to one of the 47 tiles of a blob tileset and `blob_tile` numbers them (Boris the Brave, *Tileset roundup*); `DungeonGrid::wall_blob_tile` does this for walls. `DungeonGrid::place_walls8` places walls on every empty tile next to a floor, diagonals included, so floors that only touch at a corner are sealed too.

## City generators

City generators build a `city::CityGrid` of square tiles (`CityTile`: empty ground, roads of three classes (`RoadClass`), sidewalks, buildings, parks, water, plazas and town walls). `CityGrid::road_graph` turns the roads into a `RoadGraph` of junctions and road runs. None needs a cargo feature except `CircuitBoard` (`circuit`).

### Block-subdivision city

`city::BlockCity` fills a `city::CityGrid` GTA1/2-style: the map is split recursively along alternating axes, each split laying a road across its rectangle whose class and width follow the depth (arterial 3, street 2, alley 1). Leaves become blocks: one building per lot with a random height, sometimes a park or a plaza. Streets and arterials get sidewalks, and an optional river meanders across with roads as bridges. Alternating axes make every road end on its parent's road, so the network is connected.

### TRON light cycles

`city::LightCycles`: a first rider starts in the middle; every rider rides straight, turns 90° by chance after a minimum run, and spawns riders heading off sideways. Riders stop on reaching a trail (joining it), the map's edge, or a tile beside a trail, so trails never run alongside each other. Every rider starts on a trail, so the network is connected. Trails become roads whose class follows the branch depth (arterial, street, alley), which gives neon line weights.

### Agent-based road growth

`city::RoadGrowth` simplifies [Parish & Müller 2001](https://doi.org/10.1145/383259.383292): a priority queue holds proposed segments by delay. Local constraints drop segments that leave the map, cut them at the first crossing (moved onto the crossed road's raster so the two connect) or snap them onto a nearby road end. Accepted, unconstrained segments propose more by global goals: highways follow the densest of a few headings and branch rarely; streets branch off sideways and continue while a Perlin population density, falling off from the centre, is high enough. Streets wait in the queue, so highways grow first. The segments are rasterised as 4-connected lines, with the wider class winning where roads overlap.

### Tensor-field streets

`city::TensorStreets` after [Chen et al. 2008](https://www.sci.utah.edu/~chengu/street_sig08/street_project.htm): grid and radial basis fields at random places are blended into one tensor field, each weighted by a Gaussian of the distance to its centre. RK4 streamlines along the major eigenvector become arterials, along the minor eigenvector streets. A streamline stops at the map's edge, where the field vanishes, or within the separation distance of another line of its family. Grids give parallel blocks, radial centres spokes and rings, and the blend bends one into the other. Dangling pieces outside the largest network are removed.

### Walled medieval town

`city::MedievalTown` after [Watabou](https://watabou.itch.io/medieval-fantasy-city-generator), on tiles: ward seeds in a sunflower pattern are relaxed with Lloyd's algorithm, every tile inside the town belongs to its nearest seed, and one-tile streets run along the ward borders. A ring road runs inside a `CityTile::Wall`; arterials run from the map's edge through the gates to a market plaza in the central ward. Wards split into four-tile lots, taller towards the centre, with an occasional park; farmland lies outside the wall.

### Land-use growth

`city::LandUseGrowth`: agent-based growth from a crossroads village to a zoned town, after Lechner et al. (arXiv 2507.18899) and the LUTI rewards of dos Santos, Aranha and de Carvalho (arXiv 2211.01959). Each tick, road agents branch streets off existing roads and developer agents pick the best of a few lots along roads: homes near homes and parks and away from industry, shops where homes are many and roads meet, industry far from homes. Buildings rise with the density around them; the zone of every tile (`Zone`) comes back with the map (`ZonedCity`), and fewer ticks give a prefix of the same history.

### Lots and building footprints

`city::Lots` splits the blocks of any `CityGrid` (4-connected groups of building or empty tiles) into lots: the frontage, the tiles beside a road or sidewalk, is cut into runs of a few tiles, one per lot, and every other block tile joins the nearest frontage through a multi-source flood. Every lot therefore reaches the street, and lots split by a road are renumbered so each is one piece. Lots past a size threshold get an enclosed green courtyard, and heights rise towards the centre with Perlin noise.

### Circuit boards

`city::CircuitBoard` (feature `circuit`) uses [`connector-routing`](https://sunsided.github.io/planning-and-search/crates/connector-routing/) for a TRON / PCB look: chips are scattered as obstacles inside a frame, nets join free pins on different chips, and all nets are routed at once over the orthogonal visibility graph with negotiated congestion (rip-up and reroute), then nudged apart. Chips become buildings, pins plazas, traces streets.

## Constraint-based generation

None of these needs a cargo feature. The registry runs each on a fixed preset: `block-synthesis` solves the road tileset `wfc::samples::roads` (single-run `Wfc` is library only), `overlapping-wfc` the dungeon and cave samples, `rewrite-rules` the programs in `rewrite::examples`, `chiseled-path` a path between opposite corners and `sketch-path` the sketch `chisel::WINDING`. The evolved WFC entry also wraps `OverlappingModel` (see [Evolutionary search](#evolutionary-search)).

### Wave Function Collapse

`wfc::Wfc` is simple tiled WFC ([Gumin](https://github.com/mxgmn/WaveFunctionCollapse); as constraint solving, [Karth & Smith 2017](https://doi.org/10.1145/3102071.3110566)) on any `Topology`, hexagons and irregular grids included. A `wfc::Tileset` holds up to 64 tiles (`Tile`) with a weight and one socket per slot; neighbours fit when the touching sockets (via `opposite_slot`) are equal. Domains are 64-bit sets. Each round collapses the undecided cell of lowest weighted entropy (seeded tie-breaks) to a weighted tile and propagates arc consistency (AC-3); a contradiction restores the domains before the latest choice and bans it, within a backtrack budget. `solve_with` reports collapses, settled cells and backtracks for animation.

### Overlapping Wave Function Collapse

`wfc::OverlappingModel` (square) learns every N × N window of an ASCII sample (periodic, with up to eight rotations and reflections) as a pattern weighted by its count; two patterns may neighbour when they agree on their overlap. Generation collapses pattern positions by lowest entropy and propagates bans with support counts (AC-4). A contradiction undoes the latest choice and bans its pattern there; failures that keep coming back undo twice as many choices each time, and a run that spends its backtrack budget restarts with the next seed. Every N × N window of the output is a learned pattern. `wfc::samples` ships dungeon, cave and city samples.

### Block-wise model synthesis

`wfc::BlockSynthesis` (square) solves large maps in blocks that overlap by half ([Merrell](https://paulmerrell.org/model-synthesis/)): each block is solved anew with `Wfc::solve_within`, its edge pinned by the solved cells around it, so the map stays consistent after every block. A failed block is retried as a larger punched-out block with a new seed, after [Punch-Out Model Synthesis](https://arxiv.org/abs/2501.14786). `solve_with` streams each solved block (`SolvedBlock`).

### Rewrite rules

`rewrite::Program` (square) runs a subset of [MarkovJunior](https://github.com/mxgmn/MarkovJunior)'s XML: `one` (rewrite one random match), `all` (a random maximal set of non-overlapping matches) and `prl` (every match, each with chance `p`) rule nodes inside `sequence` and `markov` nodes. Rules are rectangular `in`/`out` patterns (rows split by `/`, `*` as wildcard), applied in every rotation and reflection unless `symmetry="()"`; `steps` limits a rule node. The grid starts with the first value, and with `origin="True"` the centre holds the second. `rewrite::examples` ships a backtracker maze, a growing-tree maze and a growth blob.

### Chiseled paths

`chisel::ChiseledPath` ([Boris the Brave](https://www.boristhebrave.com/2022/03/20/chiseled-paths-revisited/)) opens every cell of any `Topology`, then visits the cells in weighted random order (Efraimidis–Spirakis keys) and closes each one that start and goal stay connected without. A needed cell stays needed, so each is checked once with a breadth-first search. What remains is a random path that never touches itself; heavier cells close earlier, so the path avoids them.

### Paths from sketches

`chisel::SketchPath` (square) follows a coarse ASCII sketch (`S` start, `G` goal, `.` empty), the goal of [Scurti & Verbrugge 2018](https://arxiv.org/abs/1808.04317): each sketch cell becomes a `scale` × `scale` block, and a `ChiseledPath` limited to the marked blocks (`with_region`) carves a simple random path from the `S` block to the `G` block. The result is a road mask per cell. Plain tiled WFC with path tiles solved only 15–26 % of attempts on winding sketches, because the path constraint is global; chiseling always succeeds when the sketch joins `S` to `G`.

## Analysis

None of these needs a cargo feature.

### Distance maps

`PassageGrid::distances_from(sources)` and `DungeonGrid::floor_distances(sources)` are multi-source breadth-first [Dijkstra maps](https://www.roguebasin.com/index.php/The_Incredible_Power_of_Dijkstra_Maps): each cell's step count to the nearest source. `PassageGrid::diameter` and `DungeonGrid::floor_diameter` find the farthest pair by two sweeps: the cell farthest from any start, then the cell farthest from that one. This is exact on perfect mazes and a lower bound with loops, and gives the best entrance and exit.

### Maze statistics

`stats::MazeStats` (from `Wall4Grid::stats` or `Wall6Grid::stats`) counts dead ends, corridors and junctions and reports the longest and the average path length of a square or hexagonal wall grid.

### Texture metrics

`stats::Texture` measures a maze on any topology with [Pullen](https://www.astrolog.org/labyrnth/algrithm.htm)'s texture ratios: dead-end ratio, branching (cells with three or more passages), river (mean length of corridor runs of two-passage cells), horizontal/vertical bias (from the cells' centres), solution ratio and turns per step along the solution. By default the solution runs between the two farthest cells, from `PassageGrid::diameter`.

### Expressive range

`stats::ExpressiveRange::sample(seeds, metrics)` records two metrics per seed, then bins them into a 2D histogram (`histogram`) or writes CSV (`to_csv`). This is the standard way in procedural content generation to compare what kinds of maps generators make. `amaze-cli range -a <registry id> -n <count>` prints every `Texture` measure per seed as CSV for plotting.

### Chokepoints

`chokepoints::Chokepoints::of(adjacency)` finds articulation points and bridges with an iterative Tarjan search: no recursion, so large maps are safe, and parallel links count as two. `PassageGrid::chokepoints` and `DungeonGrid::floor_chokepoints` apply it to mazes on any topology and to dungeon floors. Articulation points suit doors, locks and ambushes. Keeping lakes and decorations off them keeps a map connected. The dungeon furnisher uses the same search for its lock placement.

### Visibility

`visibility::field_of_view` is [symmetric shadowcasting](https://www.albertford.com/shadowcasting/) on dungeon tiles. Exact rational slopes split each quadrant's rows at walls, using an explicit stack instead of recursion. A floor tile is seen when the line between centres is clear, so sight is symmetric; walls are seen when any part is. An optional radius limits sight. `visibility::Isovists` counts each floor tile's visible floor ([Mériaux, Loría & Dudek 2026](https://arxiv.org/abs/2610.19523)) with mean, maximum and hide spots, tiles that see at most a share of the mean.

## Solvers

### Maze solvers

These implement `MazeSolver` on a `Wall4Grid` and need the `solvers` feature (on by default).

- `BfsSolver`: shortest path in unweighted grids.
- `DfsSolver`: finds any path quickly.
- `AStarSolver`: shortest path with Manhattan heuristic.
- `DeadEndFillingSolver`: prunes dead-ends and extracts the surviving route.

### Maze walkers

`solvers::WallFollower`, `solvers::Tremaux` and `solvers::RandomDepthFirst` solve mazes on any topology while only seeing the cell they stand in, and return every step for animation (`Walk`). The wall follower keeps one `Hand` on the wall, turns by the angle between cell centres and gives up when it circles an island. Trémaux marks passages and walks each at most twice; the passages marked once form the path. Random depth-first search illustrates [Gladkov & Pak 2024](https://arxiv.org/abs/2408.00978): in a planar maze whose rooms have at most three doors, with entrance and two exits at dead ends on the border, either exit comes first half the time, however near or far it is. They need the `solvers` feature.

### Dungeon solvers

Dungeons are converted to `PassabilityGrid` (1:1 mapping, no inflation) and solved with `solve_bfs()` (breadth-first search for shortest paths) or `solve_astar()` (A* search with Manhattan heuristic). Both operate on the passability representation, where floor tiles map to passable cells and walls are impassable, and need the `representations` and `solvers` features.

### Search on any topology

`planning::shortest_path`, `planning::shortest_path_bidirectional` and `planning::RealTimeAgent` (feature `heuristic-search`) are described under [Integrations](#integrations).

## Integrations

These modules use the planning crates and are off by default; each needs its cargo feature.

### Routed corridors and circuit boards

`dungeon::RoutedRooms` (feature `routing`) and `city::CircuitBoard` (feature `circuit`) route all their corridors or traces at once with [`connector-routing`](https://sunsided.github.io/planning-and-search/crates/connector-routing/); see [Routed rooms](#routed-rooms) and [Circuit boards](#circuit-boards).

### Heuristic search

`planning` (feature `heuristic-search`) searches a `PassageGrid` on any topology through [`heuristic-search`](https://sunsided.github.io/planning-and-search/crates/heuristic-search/), seen as a `PassageGraph`. Edges cost the distance between cell centres and the heuristic is the straight-line distance, which never overestimates, so `shortest_path` (A*) finds a shortest path on any topology; `shortest_path_bidirectional` runs bidirectional Dijkstra. `RealTimeAgent` is LRTA*: an agent that walks a maze it does not know, learns a heuristic from every trial (`trial`, `learned`) and converges on a shortest path.

### Crowds

`crowds::Crowd` (feature `crowds`) plans collision-free paths for many agents from random starts to random goals on a dungeon (`Crowd::on_dungeon`) or a city's roads (`Crowd::on_roads`) with [`mapf-search`](https://sunsided.github.io/planning-and-search/crates/mapf-search/): no two agents share a tile at the same time or swap tiles in one step. `Planner::Pibt` (priority inheritance with backtracking) is very fast and handles hundreds of agents, `Planner::Whca` (windowed hierarchical cooperative A*) reserves steps and replans as agents move, and `Planner::Cbs` (conflict-based search) finds the plan with the fewest total moves and waits for a few agents on small maps. `makespan`, `delay` and `positions_between` report and animate the plan.

### Evolutionary search

The `evolve` module (feature `evolve`) uses [`evolutionary-planning`](https://sunsided.github.io/planning-and-search/crates/evolutionary-planning/). With `crowds` as well, it can also measure how hard a map is for multi-agent pathfinding.

#### Quality diversity over generator settings

`evolve::Explorer` runs MAP-Elites (Mouret and Clune 2015) over a registered generator's parameters and seed. Each genome holds one gene per parameter plus one for the seed; every candidate map lands in a `bins` × `bins` grid over two `Measure`s (`Open`, `DeadEnds`, `Junctions`, and `Delay` with `crowds`), and each cell keeps the map whose open ground is best connected (`Elite`). The result spans the generator's expressive range.

#### Elite Lanes road networks

`evolve::RoadExplorer`: MAP-Elites over road networks on a lattice of junctions, after Morys-Magiera et al. (arXiv 2603.20964). A genome says which lattice roads are built; dead ends away from destinations are pruned. The archive spreads networks by length and redundancy (share of roads that are not bridges), keeping per cell the one with the shortest mean detour between random destinations (`RoadElite`), so it holds everything from minimal trees to near-complete grids.

#### Evolutionary WFC

`evolve::SampleEvolver`: after Rajesh, Khalifa and Togelius (arXiv 2607.02082), a genetic algorithm evolves the small input bitmap of overlapping WFC instead of its output. Each 6 × 6 sample is learned as 3 × 3 patterns and generates a map, scored by how far its floor share is from a target, a little per extra floor region, and a large penalty for contradictions (`EvolvedSample`). WFC keeps the local style; the evolved sample steers global goals WFC cannot express.

#### Evolutionary level repair

`evolve::LevelRepair`: a genetic algorithm after Bhaumik et al. (arXiv 2506.19359) evolves which tiles to flip between floor and rock so the floor becomes one region with the fewest edits (`RepairedLevel`). It starts from both deterministic repairs (tunnel through the fewest walls; keep the largest region), mutates by growing, shrinking or dropping flips, and ends with a pass that undoes every unneeded flip. Because it may fill a small pocket instead of digging to it, it ties or beats tunnelling.

#### Mission elites

`evolve::MissionExplorer`: MAP-Elites over lock-and-key dungeons, after Viana, Pereira and Toledo (arXiv 2202.09301). A genome of reals in 0..1 grows a tree of rooms on macro cells; each room may get a locked door whose key lies in an earlier room, so every dungeon can be completed. The archive spreads dungeons along two of rooms, locks per room and linearity (share of rooms on the way to the goal; `MissionMeasure`), keeping per cell the one closest to a target room count (`MissionElite`), and lays them out like the cyclic dungeon.

### Number-path puzzles

`puzzle::NumberPath` (feature `puzzles`) builds number-path puzzles (Numbrix or Hidato on a square grid): write `1` to `width × height` so that consecutive numbers are orthogonal neighbours. The hidden path is the unicursal labyrinth of a random perfect maze, which visits every cell; clues are removed in random order while [`constraint-search`](https://sunsided.github.io/planning-and-search/crates/constraint-search/) still proves the solution unique, so every remaining clue is needed.

### RRT networks

`rrt::RrtNetwork` (feature `rrt`) grows a rapidly-exploring random tree from the middle of the map with [`sampling-planning`](https://sunsided.github.io/planning-and-search/crates/sampling-planning/): every iteration draws a random point and extends the nearest node one step towards it, so branches fill open space and fork evenly in every direction. The branches become cave tunnels in a `DungeonGrid` (`generate`) or roads in a `CityGrid` (`generate_roads`); a branch is wider, or its road class higher, the more of the tree hangs off it. `with_blocked` keeps the tree out of given tiles.

### Moving AI benchmarks

`moving_ai::MovingAiMap` and `moving_ai::Scenario` (feature `moving-ai`) read and write the [Moving AI benchmark formats](https://movingai.com/benchmarks/formats.html): `.map` grids from a `DungeonGrid`, a `CityGrid` or a `PassabilityGrid`, and `.scen` lists of start and goal pairs with their optimal octile path length (`MovingAiMap::scenarios`). Any generated map can therefore serve as a pathfinding or multi-agent pathfinding benchmark. `amaze-cli movingai <id>` prints any registry generator's map, and `--scen <count>` also writes scenarios.

### Graph export

The `petgraph` feature implements `petgraph`'s graph traits on the edge-list representations (`EdgeList`, `HexEdgeList`), so its algorithms run on mazes directly.

## Animation API

### Maze animation

The grid-specific generators expose `generate_steps()`, which yields `GenerationStep` events (`HexGenerationStep` for hexagonal grids):

- `Visit`
- `Carve`
- `Backtrack`
- `AddToFrontier`
- `Complete`

The generic generators report `CellStep` events to a `CellVisitor` through `generate_with`.

### Dungeon animation

`DungeonWalkGenerator::generate_steps()` and `RoomCorridorGenerator::generate_steps()` yield `DungeonGenerationStep` events; most other dungeon generators and the furnisher report the same events to a `DungeonGenerationVisitor` through `generate_with` or `furnish_with`:

- `PlaceFloor { coord }`: place a single floor tile
- `StampRoom { center, half_width, half_height }`: stamp a rectangular room
- `PlaceRoom { rect }`: place a non-overlapping room (Chambers)
- `PlaceCorridor { rect }`: place a corridor between two rooms (Chambers)
- `PlaceWall { coord }`: place a wall tile during post-processing
- `PlaceWater { coord }`: flood a floor tile with water (a lake)
- `SetExit { coord }`: mark the exit position
- `PlaceEntity { coord, entity }`: place an entity in a furnishing pass
- `Complete`: generation finished

### Registry traces

`registry::Generator::generate_traced` runs any registered generator and records its maze or dungeon steps in a `registry::Trace`, up to a step budget; a trace that runs out marks itself truncated. The GUI animates registry generators this way.

These events can be consumed by GUIs and visualizers for progressive rendering.
