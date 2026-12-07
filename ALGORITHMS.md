# Algorithms in `amaze`

This document summarizes generation and solving algorithms shipped in `amaze`.

## Generators at a glance

Every generator in the registry, as the GUI's browser and `amaze-cli list` show it. A test
generates this table from the registry and fails when the two drift apart; after adding or
renaming a generator, run `UPDATE_ALGORITHMS=1 cargo test -p amaze --all-features
algorithms_md` to rewrite it. Elite Lanes, Mission elites and the other quality-diversity
entries need the `evolve` feature; the circuit board needs `circuit`.

<!-- registry:start -->
| Generator | Id | Kind | What it does |
| --- | --- | --- | --- |
| Recursive backtracker | `recursive-backtracker` | Maze | Long winding corridors with few dead ends. |
| Wilson | `wilson` | Maze | A uniform spanning tree from loop-erased random walks. |
| Aldous-Broder | `aldous-broder` | Maze | A uniform spanning tree from one random walk. |
| Reverse Aldous-Broder | `reverse-aldous-broder` | Maze | A uniform spanning tree that finishes faster than Aldous-Broder. |
| Fast-forward Aldous-Broder | `fast-forward-aldous-broder` | Maze | Aldous-Broder that jumps straight to the next new cell once its walk dawdles. |
| Houston | `houston` | Maze | Aldous-Broder until a third is visited, then Wilson. |
| Kruskal | `kruskal` | Maze | Joins random walls between separate regions; many short dead ends. |
| Prim | `prim` | Maze | Grows from one cell through random frontier cells; radial texture. |
| True Prim | `true-prim` | Maze | Prim over random edge weights; even more short dead ends. |
| Hunt and kill | `hunt-and-kill` | Maze | Random walks that restart beside the carved area; long passages. |
| Recursive division | `recursive-division` | Maze | Splits open space with walls that each have one door; long straight walls. |
| Blobby division | `blobby-division` | Maze | Recursive division along organic region borders. |
| BSP dungeon | `bsp-dungeon` | Dungeon or cave | Splits the map into leaves, puts a room in each and joins siblings. |
| Rooms and mazes | `rooms-and-mazes` | Dungeon or cave | Rooms first, a maze in the gaps, doors between them, dead ends removed. |
| Room accretion | `room-accretion` | Dungeon or cave | Rooms and caves grown onto each other door by door, with loops and lakes. |
| Cathedral | `cathedral` | Dungeon or cave | Nested splits into halls and side rooms, like early action RPG churches. |
| Cellular caves | `caves` | Dungeon or cave | Random noise smoothed by the 4-5 rule into connected caverns. |
| Infinite maze | `infinite-maze` | Dungeon or cave | An endless maze whose chunks are generated independently and always fit. |
| Land-use growth | `land-use` | City | A village grows into a zoned town: road agents branch streets, developers pick lots. |
| Ant caves | `ant-caves` | Dungeon or cave | Ruins dug by Langton's ants: blobs of pillars and rubble. |
| Reaction-diffusion | `reaction-diffusion` | Dungeon or cave | Gray-Scott stripes as walls: an organic, fingerprint-like labyrinth. |
| Noise caves | `noise-caves` | Dungeon or cave | Coherent noise cut at a threshold, then joined into one cave. |
| Drunkard's walk | `drunkards-walk` | Dungeon or cave | Random walkers dig until enough of the map is floor. |
| Diffusion-limited aggregation | `dla` | Dungeon or cave | Walkers stick to a growing cave, which branches like coral. |
| Voronoi hive | `voronoi-hive` | Dungeon or cave | Voronoi cells become rooms, with doors along a spanning tree and some loops. |
| Tunnelers | `tunnelers` | Dungeon or cave | Agents dig corridors, turn, branch and drop rooms as they go. |
| Space colonization | `space-colonization` | Dungeon or cave | Branches grow towards scattered attractors, like roots or rivers. |
| Block city | `block-city` | City | Splits the map into blocks along roads, widest first, into a grid city. |
| Light cycles | `light-cycles` | City | Riders leave trails that never run side by side; a circuit-like network. |
| Road growth | `road-growth` | City | Highways and streets grow segment by segment and snap to crossings. |
| Tensor streets | `tensor-streets` | City | Streets follow a field blended from grids and radial patterns. |
| Medieval town | `medieval-town` | City | Voronoi wards inside a wall with gates, farmland outside. |
| Evolved WFC | `evolved-wfc` | Dungeon or cave | Overlapping WFC from a 6 × 6 sample evolved to hit a floor share in one region. |
| Repaired caves | `repaired-caves` | Dungeon or cave | Cellular-automaton caves joined by evolved repair: tunnel or fill, whichever edits fewer tiles. |
| Mission elites | `mission-elites` | Dungeon or cave | Lock-and-key dungeons from a MAP-Elites archive, picked by locks and linearity. |
| Elite lanes | `elite-lanes` | City | Road networks from a MAP-Elites archive, picked by how many roads can close without cutting anyone off. |
| Circuit board | `circuit-board` | City | Chips with pads joined by routed traces, like a printed circuit board. |
<!-- registry:end -->

## Grid Topologies

Generic generators work on any `Topology` (cells with numbered neighbour slots) and carve into a `PassageGrid`:

- `SquareTopology`: 4-connected squares; converts to and from `Wall4Grid`.
- `HexTopology`: 6-connected pointy-top hexagons in axial coordinates; converts to and from `Wall6Grid`.
- `Square8Topology`: 8-connected squares with diagonal passages (Pullen's "zeta" mazes). Two diagonals through the same corner never both open (`Topology::crossing`).
- `OctagonSquareTopology`: truncated square tiling (Pullen's "upsilon" mazes); octagons with 8 neighbours alternate with 45°-rotated squares with 4.
- `TriangleTopology`: equilateral triangles alternating up and down (Pullen's "delta" mazes), 3 neighbours each.
- `PolarTopology`: concentric rings around a centre cell, subdivided to keep cells square-ish (Pullen's "theta" mazes, Buck ch. 7).
- `CairoTopology`: Cairo pentagonal tiling, 5 neighbours per cell, one equilateral pentagon per interior edge of a square lattice.
- `CubeTopology`: the six faces of a cube, `n × n` cells each, drawn as a cross-shaped net; passages fold over the twelve edges, so every cell has four neighbours and the maze has no boundary ([Buck, *Mazes for Programmers*, ch. 14](https://pragprog.com/titles/jbmaze/mazes-for-programmers/)).
- `HyperbolicTopology`: the regular `{p, q}` tiling of the hyperbolic plane (for example `{7, 3}` heptagons), a given number of rings around a centre cell, drawn in the Poincaré disk. Cells are the central polygon moved by Möbius maps and told apart by their centres on the hyperboloid, so a maze branches like a tree towards the rim. A bounded region does not need the tree-structure addressing of Celińska-Kopczyńska and Kopczyński (arXiv 2111.12040), which unbounded worlds use.
- `WrappedSquareTopology`: square grid with per-axis `Wrap` (bounded, periodic, twisted): torus, Möbius strip, Klein bottle.
- `Portals<T>`: extra two-way links between distant cells of any topology.
- `Masked<T>`: keeps a subset of another topology's cells, for example from an ASCII picture (`Masked::from_ascii`). Disconnected masks get one perfect maze per component.
- `Layered<T>`: stacks levels of any topology with up/down passages (3D mazes, multi-floor dungeons; Buck ch. 13).
- `WeaveTopology`: square grid whose passages may tunnel under straight corridors (Buck's weave mazes); `Topology::permits` keeps every crossing clean.
- `MeshTopology`: any polygon mesh, faces as cells. `MeshTopology::townscaper` builds an organic all-quad grid (triangle lattice, random merges, subdivision, relaxation; after Stålberg and Sylves).
- `MeshTopology::penrose`: a patch of the Penrose rhombus tiling (P3), thick and thin rhombi that never repeat, from repeated golden-ratio deflation of Robinson triangles; halves that meet across their cut join into rhombi. Any generator carves aperiodic mazes on it.

## Maze Generators

Generic, any topology (`MazeGenerator`):

- `RecursiveBacktracker`, `GrowingTree<S>`, `Kruskal`, `Prim`, `HuntAndKill`: the classic spanning-tree generators.
- `Wilson`, `AldousBroder`: uniform spanning trees.
- `Houston`: Aldous-Broder for the first third, then Wilson; faster than either alone and close to, but not exactly, uniform (Buck ch. 4).
- `ReverseAldousBroder`: keeps each cell's last exit instead of its first entry; also uniform (Hu, Lyons and Tang, arXiv 1907.10196).
- `FastForwardAldousBroder`: once the walk dawdles, draws its next first entry directly from a Laplacian solve over the carved cells; uniform up to solver tolerance, but slower than Aldous-Broder and Wilson on grids and simple bottleneck graphs (Tam, Dunson and Duan, arXiv 2405.03096).
- `TruePrim`, `WeightedKruskal`: minimum spanning trees over `EdgeWeights` (uniform, directional bias for "rivers", smooth value noise for swirls).
- `SlotWeights` on `RecursiveBacktracker`, `GrowingTree`, `HuntAndKill`, `Prim` and `Kruskal`: relative weights for east–west, north–south and between-layer passages, applied to every random neighbour or edge choice. A weight of 0 means "only when nothing else is left", so mazes stay perfect; equal weights reproduce the unweighted maze for the same seed. With layer weight 0, Prim and Kruskal join `n` floors with `n - 1` stairs. Wilson and Aldous-Broder keep uniform spanning trees and take no weights.
- `RecursiveDivision`: straight walls with one gap through cell centres, TRON look (Pullen).
- `BlobbyDivision`: regions split by two growing random seeds (Buck). Both divisions take an optional room size that leaves small regions open.
- `OriginShift`: CaptainLuma's origin shift; moving a tree's root keeps the maze perfect after every step, and `LiveOriginShift` animates a maze that keeps changing.

On grids with crossing diagonals, Wilson, Aldous-Broder and Reverse Aldous-Broder are no longer exactly uniform. On topologies with several connected components, every generator carves a spanning forest: one perfect maze per component.

Post-processing (`postprocess`, any topology, seeded):

- `braid`: opens each dead end with probability p, preferring dead-end neighbours; reports dead ends before and after.
- `sparsify`: fills dead ends round by round until a share of the cells is solid (Rooms and Mazes style sparse corridors).
- `add_loops`: reopens walls between open cells, at random (`LoopRule::Random`) or only when the two sides are more than `min_detour` passages apart (`LoopRule::Shortcut`, Brogue's rule).

Mazes with rooms (`RoomMaze`, any topology): rooms (disjoint cell sets; `place_rooms` scatters rectangles with a one-cell gap on square grids) are masked out, any generator fills the rest, rooms open inside, and doors join rooms and maze Kruskal-style, opening exactly the doors needed to connect everything (one per room when the maze between rooms is in one piece, more when rooms split it) plus optional extra doors for loops.

Fractal mazes (`FractalMaze`, square): a `block`×`block` maze whose cells each hold a smaller maze, `levels` times over; every coarse passage becomes one random passage between the two sub-mazes, so every level is perfect and zooming out shows the coarser ones ([Pullen](https://www.astrolog.org/labyrnth/algrithm.htm)). Any generator makes the blocks.

Labyrinths (`labyrinth`): `unicursal` doubles a perfect square maze and follows both sides of every passage, giving one closed path through every cell ([Pullen](https://www.astrolog.org/labyrnth/algrithm.htm)); `classical` lays out the seven-circuit Cretan labyrinth (circuit order 3-2-1-4-7-6-5, then the centre) on a uniform polar grid (`PolarTopology::uniform`).

Cellular automata (`automaton::CellularAutomaton`, any topology): life-like B/S rules on cells that are walls (alive) or floor (dead). `Rule::MAZE` (`B3/S12345`) and `Rule::MAZECTRIC` (`B3/S1234`) grow corridors from random noise ([LifeWiki](https://conwaylife.com/wiki/OCA:Maze)), `Rule::CAVE` (`B678/S345678`) smooths noise into caves; any rule parses from B/S notation. The Moore neighbourhood comes from `Square8Topology`. `connect_open_regions` carves the fewest walls that join all floor regions (0-1 BFS), so the result is connected but not perfect.

Grid-specific types (the generic ones above delegate for the `*4`/`*6` variants):

- `RecursiveBacktracker4`: depth-first style, long corridors.
- `GrowingTree4<S>`: configurable frontier selector (`NewestCell`, `OldestCell`, `RandomCell`, `MixedCell`).
- `Kruskal4`: randomized spanning tree generation with union-find.
- `Eller4`: row-by-row generation with `O(width)` memory.
- `Wilson4`: unbiased loop-erased random walk spanning tree.
- `HuntAndKill4`: walk until dead end, then hunt next viable seed.
- `Sidewinder4`: fast horizontal runs with periodic northward links.
- `BinaryTree4`: very fast directional-bias algorithm.
- `AldousBroder4`: uniform spanning trees by random walk.
- `Houston4`: Aldous-Broder then Wilson hybrid.
- `Prim4`: randomized Prim's algorithm with many short corridors and branches.

## Dungeon Generators

`DungeonWalkGenerator` implements procedural dungeon generation using random walk algorithms, supporting three distinct types:

### Caverns
Random walk with unconstrained step direction and distance, creating organic, cave-like structures.
- Walk continues until target floor count is reached
- Exit placed at the last walker position

### Rooms
Random walk with room stamping at regular intervals:
- Walk lengths: 9-17 steps (Unity parity: `Random.Range(9, 18)` → 9..=17)
- Room half-sizes: 1-4 (Unity parity: `Random.Range(1, 5)` → 1..=4)
- Rooms are stamped as `(2w+1)x(2h+1)` rectangular areas
- Creates dungeons with distinct chambers connected by corridors

### Winding
Variant of Rooms with probabilistic room suppression:
- Uses winding probability (0-99) to control room frequency
- Roll value in 0..100, room created when `roll > winding_probability`
- Higher values (e.g., 80) create more hallway-dominant layouts
- Lower values (e.g., 20) create more room-heavy layouts
- Default: 50% winding probability

### Chambers

`RoomCorridorGenerator` places rooms first, with collision checks and
backtracking, and joins them with corridors rather than carving a random walk.
It is the only dungeon generator that also returns the room connectivity graph
(`Room4List`, from `generate_with_graph`). Select it in the CLI with
`gen-dungeon --type chambers`; the walk-based `rooms` type
(`DungeonWalkGenerator`) instead stamps rooms during a random walk.

### Rooms and Mazes
`RoomsAndMazes` (Bob Nystrom, [Rooms and Mazes](https://journal.stuffwithstuff.com/2014/12/21/rooms-and-mazes/)): rooms scattered with a gap, a winding recursive-backtracker maze between them, doors chosen Kruskal-style plus a few extra for loops, then every dead end removed. Works in maze cells (`RoomMaze`, `sparsify`) and draws the result as tiles (`tiles_from_passages`: cells on odd coordinates, walls between, rooms without pillars). The exit is the floor farthest from the first room.

### BSP
`BspDungeon` ([RogueBasin](https://www.roguebasin.com/index.php/Basic_BSP_Dungeon_generation)): splits the map across its longer side until leaves reach the minimum size, places a room with a wall margin in every leaf, joins the two halves of every split with an L-shaped corridor between their closest rooms (bottom-up, so the whole map connects), then removes corridor stubs.

### Grid-based
`GridDungeon` ([RogueBasin](https://roguebasin.com/index.php/Grid_Based_Dungeon_Generator)): the map is split into macro cells; a maze from any generator over the macro grid (plus optional extra links) decides which neighbouring cells connect; each cell holds a room (with a set probability) or a corridor junction, joined by L-shaped corridors. Floors no room reaches and corridor stubs are removed.

### Room accretion
`RoomAccretion` ([RogueBasin](https://www.roguebasin.com/index.php/Dungeon-Building_Algorithm), shapes and passes after [Brogue](https://anderoonies.github.io/2020/03/17/brogue-generation.html)): starts with a room in the middle and repeatedly attaches a random `RoomShape` (rectangle, cross, circle, cave blob from the cellular automaton) through a one-tile door in a straight wall, keeping it only where it fits with a wall all round. Then loops open walls between floors whose walk around exceeds a minimum detour, and lakes (`TileType::Water`) flood blobs of floor unless they would split the map or drown more than a tenth of it.

### TinyKeep
`TinyKeep` (after Phi Dinh's TinyKeep): scatters rooms of random size in a disc, pushes overlapping rooms apart until a wall separates every pair, picks rooms at least 1.25 times the mean size as main rooms, joins them along the minimum spanning tree of their centres plus a share (15 % by default) of the remaining Delaunay edges (Bowyer-Watson, built in), and keeps the smaller rooms the corridors pass through. The map is sized to fit.

### Tunnelers
`Tunnelers` (after [Josh Ge's Cogmind generator](https://www.gridsagegames.com/blog/2014/06/mapgen-tunneling-algorithm/)): agents dig straight corridors 3 or 1 tiles wide, turn now and then, spawn child tunnelers sideways with half their remaining lifetime, and attach rooms to the corridor's side. Digging stops when all agents are spent or a share of the map is floor. Every dug tile touches earlier digging, so the map is connected.

### Cyclic dungeons
`CyclicDungeon` (after [Boris the Brave on Unexplored](https://www.boristhebrave.com/2021/04/10/dungeon-generation-in-unexplored/) and Joris Dormans' mission graphs): a mission graph grows on a grid of macro cells, starting from one cycle through the entrance. Rewrite rules extend a cycle with a detour, add a locked shortcut beside a detour, or hang a dead-end room off a room. The goal room is attached behind a lock far from the entrance, and each key is placed in a room reachable with the keys of lower-numbered locks only, so the puzzle is always solvable. Each macro cell then gets a room and each link a corridor whose door lies on the cell boundary, the one tile where it crosses. The result, `CyclicLayout`, carries the rooms, the locked doors and the key rooms.

### Template-path levels
`TemplateLevel` (after Derek Yu's Spelunky, as explained by [Darius Kazemi](http://tinysubversions.com/spelunkyGen/)): a grid of 10 × 8 rooms (4 × 4 by default) and a solution path that starts in the top row, runs left or right, and drops a row with chance 1/5 or at the edge until it leaves the bottom row. Each room gets an ASCII template whose exit markers cover the sides it needs; rooms off the path open random sides. Random chunks turn solid only where the room stays connected, and floors the entrance cannot reach are removed.

### Prefabs
`Prefab` and `decorate` (after [Josh Ge's map prefabs](https://www.gridsagegames.com/blog/2017/01/map-prefabs-in-depth/)): hand-made ASCII pieces (`#` wall, `.` floor, `~` water, `?` or space a wildcard) are stamped into a finished dungeon in any of their up to eight rotations and mirror images. A prefab fits where every non-wildcard tile lands on floor other than the exit; a stamp that would split the floor apart is undone, so the dungeon stays connected.

### Furnishing
`Furnisher` (the content step of [Green, Khalifa et al., *Two-step Constructive Approaches for Dungeon Generation*](https://arxiv.org/abs/1906.04660)): places entities in any finished layout. Start and goal are the ends of a longest shortest walk (double breadth-first sweep). Locks go on chokepoints that separate start from goal (articulation points on the main walk that no loop bypasses), spread evenly, and each key lies as far from the start as possible in the part reachable with the earlier keys, so the dungeon can always be completed. Rewards fill the dead ends farthest from the main walk; enemies go to random tiles away from the start and from each other.

### Zones

`zones::partition` splits any connected topology, such as a dungeon's floor under `Masked`, into connected zones of nearly equal size for biomes, difficulty bands or lock-and-key areas. It cuts balanced subtrees off a uniform spanning tree and redraws the tree when no balanced cut exists (Cannon, Duchin, Randall and Rule, *Spanning Trees and Redistricting*, arXiv 2210.01401). Balanced cuts grow rare with many zones and tight tolerances: 8 zones within 5 % on 100 × 80 cells take about 0.15 s, 12 zones within 2 % fail.

### Cathedral
`Cathedral` (after [Boris the Brave on Diablo 1](https://www.boristhebrave.com/2019/07/14/dungeon-generation-in-diablo-1/)): a central room, or with a coin flip a spine of three rooms joined by a three-tile hall, then rooms bud off every room's sides, each generation on the other axis, kept where they fit behind a one-tile wall with a door in its middle. Composable `FixUp` passes reshape the result: `Pillars` raises pillar grids in large rooms, `FillNooks` smooths notches in walls; both keep every floor reachable.

### Infinite mazes
`infinite::InfiniteMaze`: an endless maze in square chunks, each a function of the seed and its own coordinates only, after the locality condition of Najafgholizadeh and Afsharchi (arXiv 2611.01048). Inside a chunk the cells form a Wilson spanning tree; each east and south edge gets exactly one door, at a place hashed from the seed and that edge, so neighbouring chunks agree without seeing each other. Every chunk is connected and joined to all four neighbours, so the world is one region; `window` cuts any rectangle out of it, at any coordinates.

### Land-use growth
`city::LandUseGrowth`: agent-based growth from a crossroads village to a zoned town, after Lechner et al. (arXiv 2507.18899) and the LUTI rewards of dos Santos, Aranha and de Carvalho (arXiv 2211.01959). Each tick, road agents branch streets off existing roads and developer agents pick the best of a few lots along roads: homes near homes and parks and away from industry, shops where homes are many and roads meet, industry far from homes. Buildings rise with the density around them; the zone of every tile comes back with the map, and fewer ticks give a prefix of the same history.

### Elite Lanes road networks
`evolve::RoadExplorer` (feature `evolve`): MAP-Elites over road networks on a lattice of junctions, after Morys-Magiera et al. (arXiv 2603.20964). A genome says which lattice roads are built; dead ends away from destinations are pruned. The archive spreads networks by length and redundancy (share of roads that are not bridges), keeping per cell the one with the shortest mean detour between random destinations, so it holds everything from minimal trees to near-complete grids.

### Evolutionary WFC
`evolve::SampleEvolver` (feature `evolve`): after Rajesh, Khalifa and Togelius (arXiv 2607.02082), a genetic algorithm evolves the small input bitmap of overlapping WFC instead of its output. Each 6 × 6 sample is learned as 3 × 3 patterns and generates a map, scored by how far its floor share is from a target, a little per extra floor region, and a large penalty for contradictions. WFC keeps the local style; the evolved sample steers global goals WFC cannot express.

### Evolutionary level repair
`evolve::LevelRepair` (feature `evolve`): a genetic algorithm after Bhaumik et al. (arXiv 2506.19359) evolves which tiles to flip between floor and rock so the floor becomes one region with the fewest edits. It starts from both deterministic repairs (tunnel through the fewest walls; keep the largest region), mutates by growing, shrinking or dropping flips, and ends with a pass that undoes every unneeded flip. Because it may fill a small pocket instead of digging to it, it ties or beats tunnelling.

### Mission elites
`evolve::MissionExplorer` (feature `evolve`): MAP-Elites over lock-and-key dungeons, after Viana, Pereira and Toledo (arXiv 2202.09301). A genome of reals in 0..1 grows a tree of rooms on macro cells; each room may get a locked door whose key lies in an earlier room, so every dungeon can be completed. The archive spreads dungeons along two of rooms, locks per room and linearity (share of rooms on the way to the goal), keeping per cell the one closest to a target room count, and lays them out like the cyclic dungeon.

### Ant caves
`AntCaves`: Langton's ant and its many-coloured relatives (rules such as `RL`, `LLRR`, `RLR`) walk from random places, turning by the colour of each tile and moving it on to the next colour. Tiles left in any colour but the first become floor, so the caves are blobs of pillars and rubble; tunnels through the fewest walls join them.

### Reaction-diffusion labyrinths
`ReactionDiffusion`: the Gray-Scott system (Pearson, 1993) integrated on a torus from random specks, at feed 0.029 and kill 0.057 where it settles into winding stripes (the labyrinthine patterns of Hagberg and Meron, arXiv patt-sol/9401002). Stripes become walls, the gaps a fingerprint-like cave, joined by tunnels through the fewest walls. Diffusion is scaled down so stripes are three to four tiles wide.

### Cellular-automaton caves
`CaveDungeon` ([RogueBasin](https://www.roguebasin.com/index.php/Cellular_Automata_Method_for_Generating_Random_Cave-Like_Levels), [Wolverson](https://bfnightly.bracketproductions.com/chapter_27.html)): random fill (45 % by default), then smoothing over the eight neighbours with the 4-5 rule (`Rule::FOUR_FIVE`, `B5678/S45678` with walls alive) while the ring of tiles just inside the map's border stays solid, then `CaveRepair::Connect` tunnels through the fewest walls between regions or `CaveRepair::KeepLargest` fills all but the largest. Fill, generations, rule and repair are parameters. The same rule and repairs (`connect_open_regions`, `keep_largest_open_region`) work on `CellularAutomaton` over any topology, hexagons included.

### Drunkard's walk variants
`DrunkardsWalk` ([Wolverson](https://bfnightly.bracketproductions.com/chapter_28.html)): walkers stagger in random edge directions for a set lifetime, digging a square brush and its mirror images, until a share of the map is floor; floors the start cannot reach are removed. Walkers start in the centre (`Spawn::Centre`) or on random dug floor (`Spawn::RandomFloor`), and `Symmetry` mirrors horizontally, vertically or both. Presets reproduce Wolverson's variants: `new` (open area), `open_halls`, `winding_passages`, `fat_passages` and `fearful_symmetry`. The Unity-style `DungeonWalkGenerator` stays as it is.

### Diffusion-limited aggregation
`DiffusionLimitedAggregation` ([Wolverson](https://bfnightly.bracketproductions.com/chapter_30.html)): a small plus-shaped seed cave grows where walkers meet it, giving coral-like branches. `Aggregation::WalkInwards` walkers start anywhere and stick when they bump into the cave, `WalkOutwards` walkers leave the cave from its centre and dig the first tile outside, and `CentralAttractor` walkers head straight for the centre. Brush size, `Symmetry` and floor share are parameters; `insectoid` is Wolverson's mirrored central-attractor preset.

### Voronoi hive
`VoronoiHive` ([Wolverson](https://bfnightly.bracketproductions.com/chapter_33.html)): every tile belongs to its nearest seed under a `Distance` (Euclidean, Manhattan or Chebyshev, each with its own cell shapes), a one-tile wall runs along every cell boundary, and doors join neighbouring floor regions along a random spanning tree plus a share of extra doors for loops. Doors join regions rather than seeds, since ties can split a cell into pieces.

### Noise caves
`NoiseCaves` over the in-crate `noise::Noise` (seeded Perlin, simplex and Worley noise with fractal octaves, no dependency): tiles above a threshold become floor, optionally after a domain warp that swirls the shapes, then the open regions are joined (`CaveRepair::Connect`) or reduced to the largest (`KeepLargest`) with the cellular automaton's region repair. `NoiseKind::Perlin` and `Simplex` give blobby caves; `WorleyEdges` thresholds `F2 − F1` into open cells with walls along their borders. Frequency, octaves, threshold and warp are parameters.

### Space colonization
`SpaceColonization` ([Runions et al. 2007](https://algorithmicbotany.org/papers/colonization.egwnp2007.html)): a tree grows from the bottom centre towards scattered attractors (`Attractors::Uniform` or noise-weighted). Each attractor pulls its nearest node within the influence radius, each pulled node grows one tile along its mean pull, and attractors within the kill radius are consumed. Branches are rasterised as 4-connected lines with a brush that is widest at the trunk and thins with the square root of the leaves below, giving river deltas, root caves or village paths.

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

### Lots and building footprints
`city::Lots` splits the blocks of any `CityGrid` (4-connected groups of building or empty tiles) into lots: the frontage, the tiles beside a road or sidewalk, is cut into runs of a few tiles, one per lot, and every other block tile joins the nearest frontage through a multi-source flood. Every lot therefore reaches the street, and lots split by a road are renumbered so each is one piece. Lots past a size threshold get an enclosed green courtyard, and heights rise towards the centre with Perlin noise.

### Circuit boards
`city::CircuitBoard` (feature `circuit`) uses [`connector-routing`](https://sunsided.github.io/planning-and-search/crates/connector-routing/) for a TRON / PCB look: chips are scattered as obstacles inside a frame, nets join free pins on different chips, and all nets are routed at once over the orthogonal visibility graph with negotiated congestion (rip-up and reroute), then nudged apart. Chips become buildings, pins plazas, traces streets.

### Wave Function Collapse
`wfc::Wfc` is simple tiled WFC ([Gumin](https://github.com/mxgmn/WaveFunctionCollapse); as constraint solving, [Karth & Smith 2017](https://doi.org/10.1145/3102071.3110566)) on any `Topology`, hexagons and irregular grids included. A `wfc::Tileset` holds up to 64 tiles with a weight and one socket per slot; neighbours fit when the touching sockets (via `opposite_slot`) are equal. Domains are 64-bit sets. Each round collapses the undecided cell of lowest weighted entropy (seeded tie-breaks) to a weighted tile and propagates arc consistency (AC-3); a contradiction restores the domains before the latest choice and bans it, within a backtrack budget. `solve_with` reports collapses, settled cells and backtracks for animation.

### Overlapping Wave Function Collapse
`wfc::OverlappingModel` learns every N × N window of an ASCII sample (periodic, with up to eight rotations and reflections) as a pattern weighted by its count; two patterns may neighbour when they agree on their overlap. Generation collapses pattern positions by lowest entropy and propagates bans with support counts (AC-4), restarting with the next seed on a contradiction. Every N × N window of the output is a learned pattern. `wfc::samples` ships dungeon, cave and city samples.

### Block-wise model synthesis
`wfc::BlockSynthesis` solves large square maps in blocks that overlap by half ([Merrell](https://paulmerrell.org/model-synthesis/)): each block is solved anew with `Wfc::solve_within`, its edge pinned by the solved cells around it, so the map stays consistent after every block. A failed block is retried as a larger punched-out block with a new seed, after [Punch-Out Model Synthesis](https://arxiv.org/abs/2501.14786). `solve_with` streams each solved block.

### Rewrite rules
`rewrite::Program` runs a subset of [MarkovJunior](https://github.com/mxgmn/MarkovJunior)'s XML: `one` (rewrite one random match), `all` (a random maximal set of non-overlapping matches) and `prl` (every match, each with chance `p`) rule nodes inside `sequence` and `markov` nodes. Rules are rectangular `in`/`out` patterns (rows split by `/`, `*` as wildcard), applied in every rotation and reflection unless `symmetry="()"`; `steps` limits a rule node. The grid starts with the first value, and with `origin="True"` the centre holds the second. `rewrite::examples` ships a backtracker maze, a growing-tree maze and a growth blob.

### Chiseled paths
`chisel::ChiseledPath` ([Boris the Brave](https://www.boristhebrave.com/2022/03/20/chiseled-paths-revisited/)) opens every cell of any `Topology`, then visits the cells in weighted random order (Efraimidis–Spirakis keys) and closes each one that start and goal stay connected without. A needed cell stays needed, so each is checked once with a breadth-first search. What remains is a random path that never touches itself; heavier cells close earlier, so the path avoids them.

### Paths from sketches
`chisel::SketchPath` follows a coarse ASCII sketch (`S` start, `G` goal, `.` empty), the goal of [Scurti & Verbrugge 2018](https://arxiv.org/abs/1808.04317): each sketch cell becomes a `scale` × `scale` block, and a `ChiseledPath` limited to the marked blocks (`with_region`) carves a simple random path from the `S` block to the `G` block. The result is a road mask per cell. Plain tiled WFC with path tiles solved only 15–26 % of attempts on winding sketches, because the path constraint is global; chiseling always succeeds when the sketch joins `S` to `G`.

### Distance maps
`PassageGrid::distances_from(sources)` and `DungeonGrid::floor_distances(sources)` are multi-source breadth-first [Dijkstra maps](https://www.roguebasin.com/index.php/The_Incredible_Power_of_Dijkstra_Maps): each cell's step count to the nearest source. `PassageGrid::diameter` and `DungeonGrid::floor_diameter` find the farthest pair by two sweeps: the cell farthest from any start, then the cell farthest from that one. This is exact on perfect mazes and a lower bound with loops, and gives the best entrance and exit.

### Texture metrics
`stats::Texture` measures a maze on any topology with [Pullen](https://www.astrolog.org/labyrnth/algrithm.htm)'s texture ratios: dead-end ratio, branching (cells with three or more passages), river (mean length of corridor runs of two-passage cells), horizontal/vertical bias (from the cells' centres), solution ratio and turns per step along the solution. By default the solution runs between the two farthest cells, from `PassageGrid::diameter`.

### Chokepoints
`chokepoints::Chokepoints::of(adjacency)` finds articulation points and bridges with an iterative Tarjan search: no recursion, so large maps are safe, and parallel links count as two. `PassageGrid::chokepoints` and `DungeonGrid::floor_chokepoints` apply it to mazes on any topology and to dungeon floors. Articulation points suit doors, locks and ambushes. Keeping lakes and decorations off them keeps a map connected. The dungeon furnisher uses the same search for its lock placement.

### Maze walkers
`solvers::WallFollower`, `solvers::Tremaux` and `solvers::RandomDepthFirst` solve mazes on any topology while only seeing the cell they stand in, and return every step for animation. The wall follower turns by the angle between cell centres and gives up when it circles an island. Trémaux marks passages and walks each at most twice; the passages marked once form the path. Random depth-first search illustrates [Gladkov & Pak 2024](https://arxiv.org/abs/2408.00978): in a planar maze whose rooms have at most three doors, with entrance and two exits at dead ends on the border, either exit comes first half the time, however near or far it is.

### Expressive range
`stats::ExpressiveRange::sample(seeds, metrics)` records two metrics per seed, then bins them into a 2D histogram (`histogram`) or writes CSV (`to_csv`). This is the standard way in procedural content generation to compare what kinds of maps generators make. `amaze-cli range -a <algorithm> -n <count>` prints every `Texture` measure per seed as CSV for plotting.

### Visibility
`visibility::field_of_view` is [symmetric shadowcasting](https://www.albertford.com/shadowcasting/) on dungeon tiles. Exact rational slopes split each quadrant's rows at walls, using an explicit stack instead of recursion. A floor tile is seen when the line between centres is clear, so sight is symmetric; walls are seen when any part is. An optional radius limits sight. `visibility::Isovists` counts each floor tile's visible floor ([Mériaux, Loría & Dudek 2026](https://arxiv.org/abs/2610.19523)) with mean, maximum and hide spots, tiles that see at most a share of the mean.

### Generation Features
- Deterministic seeded RNG for reproducible results
- Automatic wall placement around floor tiles
- Exit marker at last accepted floor position
- Edge mask computation for rendering optimization
- Animation step events for progressive visualization

## Solvers

### Maze Solvers
- `BfsSolver`: shortest path in unweighted grids.
- `DfsSolver`: finds any path quickly.
- `AStarSolver`: shortest path with Manhattan heuristic.
- `DeadEndFillingSolver`: prunes dead-ends and extracts the surviving route.

### Dungeon Solvers
Dungeons are converted to `PassabilityGrid` (1:1 mapping, no inflation) and solved using:
- `solve_bfs()`: Breadth-first search for shortest paths
- `solve_astar()`: A* search with Manhattan heuristic

Both solvers operate on the passability representation where floor tiles map to passable cells and walls are impassable.

## Animation API

### Maze Animation
All maze generators expose `generate_steps()` which yields `GenerationStep` events:

- `Visit`
- `Carve`
- `Backtrack`
- `AddToFrontier`
- `Complete`

### Dungeon Animation
`DungeonWalkGenerator.generate_steps()` yields `DungeonGenerationStep` events:

- `PlaceFloor { coord }` - Place a single floor tile
- `PlaceWall { coord }` - Place a wall tile during post-processing
- `StampRoom { center, half_width, half_height }` - Stamp a rectangular room
- `SetExit { coord }` - Mark the exit position
- `Complete` - Generation finished

These events can be consumed by GUIs and visualizers for progressive rendering.
