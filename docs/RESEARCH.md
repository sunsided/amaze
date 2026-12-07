# Map generation research

Survey of maze, dungeon, cave, city and constraint-based map generation techniques for amaze, collected in December 2026 from the procedural generation community (RogueBasin, Red Blob Games, Jamis Buck, Boris the Brave, Bob Nystrom, Josh Ge, Herbert Wolverson, Maxim Gumin) and from arXiv. Each entry links the GitHub issue that tracks it.

## Where amaze stands

- Square 4-connected mazes: Recursive Backtracker, Growing Tree, Kruskal, Prim (simplified), Eller, Wilson, Hunt-and-Kill, Sidewinder, Binary Tree.
- Hex 6-connected mazes: Recursive Backtracker, Growing Tree, Aldous-Broder.
- Tile dungeons: random-walk Caverns, Rooms and Winding, and the Chambers room-and-corridor generator.
- No 8-connected or other topologies, and every generator is written per grid.

## Key finding

Every maze algorithm in amaze is a graph search or spanning-tree construction. Binary Tree, Sidewinder and Eller additionally rely on rows and columns, so they stay square-specific; all others only need a neighbour graph. A neighbour-graph `Topology` abstraction (#28) lets all of them run on 8-connected, octagon-square, triangle, polar, Cairo pentagonal, 3D, weave, wrapped, irregular, hyperbolic and aperiodic grids. This is the highest-leverage change and the foundation for most issues below.

## Top picks

- #28 Introduce a `Topology` neighbour-graph abstraction and generic passage grid: unlocks every topology.
- #54 Rooms and Mazes dungeon (Nystrom): Rooms and Mazes: best-looking classic dungeons.
- #72 Block-subdivision city (GTA1/2 look): block-subdivision city: the GTA1/2 look cheaply.
- #73 TRON light-cycle agents: TRON light cycles: tiny, striking with the neon theme.
- #79 Simple tiled WFC with backtracking on any topology: WFC on any topology.
- #81 Block-wise model synthesis for large and infinite maps (POMS, N-WFC): POMS: WFC at scale without contradictions.
- #44 Reverse Aldous-Broder (last-exit uniform spanning trees): Reverse Aldous-Broder: provably uniform, almost unknown.
- #119 Mazes on aperiodic tilings (hat monotile, Penrose): hat-monotile mazes: no maze library has them.
- #108 Moving AI `.map` / `.scen` export and import: Moving AI export: every generator becomes a MAPF benchmark generator.
- #110 Multi-agent crowds and traffic via `mapf-search`: MAPF traffic on generated cities.

## Topology abstraction and new grid types (#18)

Every maze algorithm in amaze is a graph search or spanning-tree construction, but each is written for one grid: Recursive Backtracker and Growing Tree exist as `*4` and `*6`, six algorithms only for squares, and Aldous-Broder only for hex. Binary Tree, Sidewinder and Eller rely on rows and columns and stay square-specific. A neighbour-graph `Topology` abstraction lets every spanning-tree algorithm run on 8-connected squares, octagon-square, triangle, polar, Cairo pentagonal, 3D, weave and wrapped grids without further per-grid code.

This epic covers the abstraction, the port of existing generators, and the new grid types (4-, 5-, 6- and 8-connected and mixed).

| Issue | Topic | Size | References |
|---|---|---|---|
| #28 | **Introduce a `Topology` neighbour-graph abstraction and generic passage grid**<br>All grids. Output: any maze kind. | L | [Walter D. Pullen, Maze Algorithms](https://www.astrolog.org/labyrnth/algrithm.htm)<br>[Sylves grid library (Boris the Brave)](https://boristhebrave.com/docs/sylves/1/)<br>[Red Blob Games, Grid parts and relationships](https://www.redblobgames.com/grids/parts/)<br>[Jamis Buck, *Mazes for Programmers* (Pragmatic Bookshelf, 2015)](https://pragprog.com/titles/jbmaze/mazes-for-programmers/) |
| #29 | **Port spanning-tree generators to the generic topology**<br>Any topology. Output: perfect mazes. | L | [Jamis Buck, *Mazes for Programmers* (Pragmatic Bookshelf, 2015)](https://pragprog.com/titles/jbmaze/mazes-for-programmers/)<br>[Walter D. Pullen, Maze Algorithms](https://www.astrolog.org/labyrnth/algrithm.htm) |
| #30 | **8-connected square grid with diagonal passages (Pullen's "zeta" mazes)**<br>8-connected square. Output: perfect or braid mazes; also the basis for 8-neighbour dungeons. | M | [Walter D. Pullen, Maze Algorithms](https://www.astrolog.org/labyrnth/algrithm.htm) |
| #31 | **Octagon-square grid (truncated square tiling, Pullen's "upsilon" mazes)**<br>Mixed 8/4. Output: perfect mazes. | M | [Walter D. Pullen, Maze Algorithms](https://www.astrolog.org/labyrnth/algrithm.htm)<br>[Jamis Buck, *Mazes for Programmers* (Pragmatic Bookshelf, 2015)](https://pragprog.com/titles/jbmaze/mazes-for-programmers/) |
| #32 | **Triangle grid (Pullen's "delta" mazes)**<br>3-connected. Output: perfect mazes. | M | [Jamis Buck, *Mazes for Programmers* (Pragmatic Bookshelf, 2015)](https://pragprog.com/titles/jbmaze/mazes-for-programmers/)<br>[Walter D. Pullen, Maze Algorithms](https://www.astrolog.org/labyrnth/algrithm.htm) |
| #33 | **Polar grid for circular mazes (Pullen's "theta" mazes)**<br>Polar. Output: perfect mazes, labyrinths (see unicursal issue). | M | [Jamis Buck, *Mazes for Programmers* (Pragmatic Bookshelf, 2015)](https://pragprog.com/titles/jbmaze/mazes-for-programmers/)<br>[Walter D. Pullen, Maze Algorithms](https://www.astrolog.org/labyrnth/algrithm.htm) |
| #34 | **Cairo pentagonal grid (5-connected)**<br>5-connected. Output: perfect mazes. | M | [Sylves grid library (Boris the Brave)](https://boristhebrave.com/docs/sylves/1/)<br>[Cairo pentagonal tiling](https://en.wikipedia.org/wiki/Cairo_pentagonal_tiling) |
| #35 | **Wrapping topologies: torus, Möbius strip, Klein bottle and portals**<br>Square and hex wrappers. Output: perfect mazes on non-planar surfaces. | S | [Jamis Buck, *Mazes for Programmers* (Pragmatic Bookshelf, 2015)](https://pragprog.com/titles/jbmaze/mazes-for-programmers/) |
| #36 | **Masks: generate on arbitrary cell subsets**<br>Any topology. Output: shaped mazes. | S | [Jamis Buck, *Mazes for Programmers* (Pragmatic Bookshelf, 2015)](https://pragprog.com/titles/jbmaze/mazes-for-programmers/) |
| #37 | **3D and multi-level grids**<br>Square/hex × layers. Output: perfect 3D mazes, multi-floor dungeons. | M | [Jamis Buck, *Mazes for Programmers* (Pragmatic Bookshelf, 2015)](https://pragprog.com/titles/jbmaze/mazes-for-programmers/) |
| #38 | **Weave mazes (passages crossing over and under)**<br>Square. Output: perfect 2.5D mazes. | M | [Jamis Buck, Weave mazes](https://weblog.jamisbuck.org/2011/3/4/maze-generation-weave-mazes)<br>[Kruskal weave gist](https://gist.github.com/jamis/856138)<br>[Jamis Buck, *Mazes for Programmers* (Pragmatic Bookshelf, 2015)](https://pragprog.com/titles/jbmaze/mazes-for-programmers/) |
| #39 | **Townscaper-style relaxed irregular quad grid**<br>Irregular 4-connected. Output: organic perfect mazes, WFC grids. | M | [Sylves grid library (Boris the Brave)](https://boristhebrave.com/docs/sylves/1/)<br>[Sylves Townscaper tutorial](https://boristhebrave.com/docs/sylves/1/articles/tutorials/townscaper.html) |

## More maze algorithms and maze post-processing (#19)

Maze algorithms that are missing today (Recursive Division, Houston, Origin Shift, Reverse Aldous-Broder, cellular-automaton mazes, labyrinths, fractal mazes) and post-processing that turns perfect mazes into braided or room-bearing ones.

| Issue | Topic | Size | References |
|---|---|---|---|
| #40 | **Aldous-Broder on every grid plus the Houston hybrid**<br>Any topology. Output: uniform perfect mazes. | S | [Walter D. Pullen, Maze Algorithms](https://www.astrolog.org/labyrnth/algrithm.htm)<br>[Jamis Buck, *Mazes for Programmers* (Pragmatic Bookshelf, 2015)](https://pragprog.com/titles/jbmaze/mazes-for-programmers/) |
| #41 | **Recursive Division (with room-leaving variant)**<br>Square (polar possible). Output: perfect mazes, or mazes with rooms. | S | [Jamis Buck, Recursive division](https://weblog.jamisbuck.org/2011/1/12/maze-generation-recursive-division-algorithm)<br>[Jamis Buck, *Mazes for Programmers* (Pragmatic Bookshelf, 2015)](https://pragprog.com/titles/jbmaze/mazes-for-programmers/) |
| #42 | **Blobby recursive division**<br>Any topology. Output: perfect mazes. | M | [Jamis Buck, *Mazes for Programmers* (Pragmatic Bookshelf, 2015)](https://pragprog.com/titles/jbmaze/mazes-for-programmers/) |
| #43 | **Origin Shift: animated maze that stays perfect**<br>Any topology. Output: perfect mazes, continuous animation. | S | [CaptainLuma, Origin Shift (2024)](https://www.youtube.com/watch?v=zbXKcDVV4G0)<br>[PICO-8 port with explanation](https://lexaloffle.com/bbs/?pid=155868) |
| #44 | **Reverse Aldous-Broder (last-exit uniform spanning trees)**<br>Any topology. Output: uniform perfect mazes. | S | [Hu, Lyons, Tang, *A reverse Aldous/Broder algorithm* (2019)](https://arxiv.org/abs/1907.10196) |
| #45 | **True (weighted) Prim and biased / noise-weighted Kruskal**<br>Any topology. Output: perfect mazes with controllable texture. | S | [Jamis Buck, Prim's algorithm](https://weblog.jamisbuck.org/2011/1/10/maze-generation-prim-s-algorithm)<br>[Jamis Buck, Kruskal's algorithm](https://weblog.jamisbuck.org/2011/1/3/maze-generation-kruskal-s-algorithm) |
| #46 | **Cellular-automaton mazes (Maze B3/S12345, Mazectric B3/S1234)**<br>8-neighbourhood on square cells (hex variant possible). Output: braid-like corridors. | S | [LifeWiki, Maze rule](https://conwaylife.com/wiki/OCA:Maze) |
| #47 | **Unicursal labyrinths and classical (Cretan) labyrinths**<br>Square, polar. Output: unicursal paths. | M | [Walter D. Pullen, Maze Algorithms](https://www.astrolog.org/labyrnth/algrithm.htm)<br>[Labyrinth](https://en.wikipedia.org/wiki/Labyrinth) |
| #48 | **Fractal / recursive mazes**<br>Square (any topology in principle). Output: perfect hierarchical mazes. | M | [Walter D. Pullen, Maze Algorithms](https://www.astrolog.org/labyrnth/algrithm.htm) |
| #49 | **Braiding: remove dead ends with probability p**<br>Any topology. Output: braid mazes. | S | [Jamis Buck, *Mazes for Programmers* (Pragmatic Bookshelf, 2015)](https://pragprog.com/titles/jbmaze/mazes-for-programmers/) |
| #50 | **Sparseness: fill dead ends to a target density**<br>Any topology. Output: sparse mazes. | S | [Bob Nystrom, Rooms and Mazes](https://journal.stuffwithstuff.com/2014/12/21/rooms-and-mazes/)<br>[Jamis Buck, *Mazes for Programmers* (Pragmatic Bookshelf, 2015)](https://pragprog.com/titles/jbmaze/mazes-for-programmers/) |
| #51 | **Loop insertion (random and Brogue-style shortcut rule)**<br>Any topology and tile dungeons. Output: braid mazes, looped dungeons. | S | [Brogue generation write-up](https://anderoonies.github.io/2020/03/17/brogue-generation.html) |
| #52 | **Pre-carved rooms inside mazes**<br>Square (any topology via masks). Output: mazes with rooms. | S | [Jamis Buck, *Mazes for Programmers* (Pragmatic Bookshelf, 2015)](https://pragprog.com/titles/jbmaze/mazes-for-programmers/) |

## Nicer dungeons (#20)

Room-and-corridor dungeons beyond the current random walk and Chambers generators: Rooms and Mazes, BSP, accretion (Brogue), TinyKeep, Cogmind tunnelers, cyclic lock-and-key generation, Spelunky templates, prefabs, and a furnishing pass. Starts with 8-neighbour helpers and autotiling, which every nicer renderer needs.

| Issue | Topic | Size | References |
|---|---|---|---|
| #53 | **8-neighbour tile helpers and autotiling for `DungeonGrid`**<br>Tile grids. Output: tile indices for renderers. | M | [Boris the Brave, Tileset roundup](https://www.boristhebrave.com/2013/07/14/tileset-roundup/) |
| #54 | **Rooms and Mazes dungeon (Nystrom)**<br>Square tiles. Output: rooms + winding corridors. | M | [Bob Nystrom, Rooms and Mazes](https://journal.stuffwithstuff.com/2014/12/21/rooms-and-mazes/) |
| #55 | **BSP dungeon**<br>Square tiles. Output: rooms + corridors. | S | [RogueBasin, Basic BSP dungeon generation](https://www.roguebasin.com/index.php/Basic_BSP_Dungeon_generation)<br>[Fiuza Vieira et al., *A Novel Procedural Generation for Level Design of Mansions and Dungeons* (2026)](https://arxiv.org/abs/2606.03857) |
| #56 | **Grid-cell dungeon (macro cells)**<br>Square tiles. Output: rooms + corridors. | S | [RogueBasin, Grid based dungeon generator](https://roguebasin.com/index.php/Grid_Based_Dungeon_Generator) |
| #57 | **Room accretion with Brogue-style shaped rooms and lakes**<br>Square tiles. Output: organic rooms + doors. | M | [RogueBasin, Dungeon-building algorithm](https://www.roguebasin.com/index.php/Dungeon-Building_Algorithm)<br>[Brogue generation write-up](https://anderoonies.github.io/2020/03/17/brogue-generation.html) |
| #58 | **TinyKeep-style dungeon (separation, Delaunay, MST + loops)**<br>Square tiles (continuous layout step). Output: rooms + corridors with loops. | M | [A. Adonaac, Procedural dungeon generation algorithm (TinyKeep)](https://www.gamedeveloper.com/programming/procedural-dungeon-generation-algorithm) |
| #59 | **Cogmind-style tunneler agents**<br>Square tiles. Output: corridors + rooms. | M | [Josh Ge, Mapgen: tunneling algorithm](https://www.gridsagegames.com/blog/2014/06/mapgen-tunneling-algorithm/)<br>[Josh Ge, Procedural map generation](https://www.gridsagegames.com/blog/2014/06/procedural-map-generation/) |
| #60 | **Cyclic dungeon generation with lock-and-key (Dormans / Unexplored)**<br>Graph, embedded on square tiles. Output: rooms + corridors + lock/key metadata. | L | [Boris the Brave, Dungeon generation in Unexplored](https://www.boristhebrave.com/2021/04/10/dungeon-generation-in-unexplored/)<br>[Boris the Brave, Graph rewriting](https://www.boristhebrave.com/2021/04/02/graph-rewriting/)<br>Joris Dormans, *Adventures in Level Design: Generating Missions and Spaces for Action Adventure Games* (PCG workshop 2010) |
| #61 | **Spelunky-style template rooms with a guaranteed path**<br>Square tiles. Output: template-based levels. | M | [Darius Kazemi, Spelunky generator lessons](http://tinysubversions.com/spelunkyGen/) |
| #62 | **Prefab / vault stamping from ASCII**<br>Square tiles. Output: decorated dungeons. | S | [Josh Ge, Map prefabs in depth](https://www.gridsagegames.com/blog/2017/01/map-prefabs-in-depth/) |
| #63 | **Two-step furnishing pass: start, goal, keys, rewards**<br>Any tile map. Output: dungeon + entity placements. | M | [Green, Khalifa et al., *Two-step Constructive Approaches for Dungeon Generation* (2019)](https://arxiv.org/abs/1906.04660) |
| #64 | **Diablo-1-style nested room splitting with theme fix-ups**<br>Square tiles. Output: rooms + halls. | M | [Boris the Brave, Dungeon generation in Diablo 1](https://www.boristhebrave.com/2019/07/14/dungeon-generation-in-diablo-1/) |

## Caves and organic generators (#21)

Cellular automata, drunkard's walk variants, diffusion-limited aggregation, Voronoi hives, noise thresholding and space colonization.

| Issue | Topic | Size | References |
|---|---|---|---|
| #65 | **Cellular-automata caves with region connectivity repair**<br>Square (8-neighbour), hex. Output: caves. | S | [RogueBasin, Cellular automata cave generation](https://www.roguebasin.com/index.php/Cellular_Automata_Method_for_Generating_Random_Cave-Like_Levels)<br>[Herbert Wolverson, Roguelike Tutorial, cellular automata chapter](https://bfnightly.bracketproductions.com/chapter_27.html) |
| #66 | **Drunkard's walk variants (multi-walker, brush size, symmetry)**<br>Square tiles. Output: caves. | S | [Herbert Wolverson, Roguelike Tutorial, drunkard's walk chapter](https://bfnightly.bracketproductions.com/chapter_28.html)<br>[Herbert Wolverson, *Procedural Map Generation* talk (Roguelike Celebration 2020)](https://www.youtube.com/watch?v=TlLIOgWYVpI) |
| #67 | **Diffusion-limited aggregation caves**<br>Any tiles. Output: branching caves. | S | [Herbert Wolverson, Roguelike Tutorial, diffusion-limited aggregation chapter](https://bfnightly.bracketproductions.com/chapter_30.html) |
| #68 | **Voronoi hive dungeon**<br>Any tiles. Output: cell-like rooms. | S | [Herbert Wolverson, Roguelike Tutorial, Voronoi hive chapter](https://bfnightly.bracketproductions.com/chapter_32.html) |
| #69 | **Noise thresholding: Perlin, simplex and Worley caves**<br>Any tiles. Output: caves, islands, cell patterns. | S | [Red Blob Games, Making maps with noise](https://www.redblobgames.com/maps/terrain-from-noise/) |
| #70 | **Space colonization for organic rivers and paths**<br>Continuous, rasterised to tiles. Output: branching networks. | M | [Runions et al., *Modeling Trees with a Space Colonization Algorithm* (2007)](https://algorithmicbotany.org/papers/colonization.egwnp2007.html) |

## Cities and streets (GTA1/2 top-down, TRON grid) (#22)

Top-down city maps in the spirit of GTA1/GTA2 (blocks, arterials, alleys, buildings, parks, water) and the TRON light-cycle grid aesthetic. Starts with a `CityGrid` representation, then block subdivision, light-cycle agents, agent-based road growth (Parish & Müller), tensor-field streets (Chen et al.), Watabou-style towns and circuit-trace routing.

| Issue | Topic | Size | References |
|---|---|---|---|
| #71 | **`CityGrid` representation with road classes and road autotiling**<br>Square tiles. Output: city maps. | M | – |
| #72 | **Block-subdivision city (GTA1/2 look)**<br>Square tiles. Output: grid-ish city. | M | [RogueBasin, Basic BSP dungeon generation (same split idea)](https://www.roguebasin.com/index.php/Basic_BSP_Dungeon_generation) |
| #73 | **TRON light-cycle agents**<br>Square (8-connected variant with 45° turns). Output: road/trail networks. | S | [Cogmind tunneling (related agent model)](https://www.gridsagegames.com/blog/2014/06/mapgen-tunneling-algorithm/) |
| #74 | **Agent-based road growth (simplified Parish & Müller)**<br>Continuous, rasterised. Output: organic road networks. | L | [Parish & Müller, *Procedural Modeling of Cities* (SIGGRAPH 2001)](https://doi.org/10.1145/383259.383292)<br>[Interactive explainer and implementation](https://phiresky.github.io/procedural-cities/) |
| #75 | **Tensor-field streets (Chen et al. 2008)**<br>Continuous, rasterised. Output: street networks. | L | [Chen et al., *Interactive Procedural Street Modeling* (SIGGRAPH 2008)](https://www.sci.utah.edu/~chengu/street_sig08/street_project.htm)<br>[Open-source reference implementation](https://github.com/ProbableTrain/MapGenerator) |
| #76 | **Watabou-style walled medieval town**<br>Continuous, rasterised. Output: town plans. | L | [Watabou, Medieval Fantasy City Generator](https://watabou.itch.io/medieval-fantasy-city-generator)<br>[Source of the original generator](https://github.com/watabou/TownGeneratorOS) |
| #77 | **Lots and building footprints inside blocks**<br>Square tiles. Output: lots + buildings. | M | – |
| #78 | **Circuit-trace / PCB routing look**<br>Square tiles (45° variant on 8-connected). Output: trace networks. | M | [connector-routing](https://sunsided.github.io/planning-and-search/crates/connector-routing/) |

## Constraint-based generation (WFC family) (#23)

Wave Function Collapse (tiled and overlapping), block-wise model synthesis for large maps (POMS, N-WFC), a MarkovJunior-style rewrite engine, chiseled paths and path-constrained WFC.

| Issue | Topic | Size | References |
|---|---|---|---|
| #79 | **Simple tiled WFC with backtracking on any topology**<br>Any topology. Output: tile maps. | M | [Maxim Gumin, WaveFunctionCollapse](https://github.com/mxgmn/WaveFunctionCollapse)<br>[Boris the Brave, WFC explained](https://www.boristhebrave.com/2020/04/13/wave-function-collapse-explained/)<br>[Karth & Smith, *WaveFunctionCollapse is Constraint Solving in the Wild* (FDG 2017)](https://doi.org/10.1145/3102071.3110566) |
| #80 | **Overlapping WFC (learn N×N patterns from a sample)**<br>Square. Output: tile maps resembling the sample. | L | [Maxim Gumin, WaveFunctionCollapse](https://github.com/mxgmn/WaveFunctionCollapse) |
| #81 | **Block-wise model synthesis for large and infinite maps (POMS, N-WFC)**<br>Square (hex with adjusted adjacency). Output: large tile maps. | L | [Merrell, Model Synthesis](https://paulmerrell.org/model-synthesis/)<br>[Zzyzek, *Punch Out Model Synthesis* (2025)](https://arxiv.org/abs/2501.14786)<br>[Nie et al., *Extend Wave Function Collapse to Large-Scale Content Generation* (2023)](https://arxiv.org/abs/2308.07307) |
| #82 | **MarkovJunior-style rewrite-rule engine**<br>Square (3D later). Output: anything expressible as rewrites. | L | [Maxim Gumin, MarkovJunior](https://github.com/mxgmn/MarkovJunior) |
| #83 | **Chiseled paths**<br>Any topology. Output: random paths. | M | [Boris the Brave, Chiseled paths revisited](https://www.boristhebrave.com/2022/03/20/chiseled-paths-revisited/) |
| #84 | **Path generation with WFC from sketches**<br>Square. Output: paths. | M | [Scurti & Verbrugge, *Generating Paths with WFC* (2018)](https://arxiv.org/abs/1808.04317) |

## Analysis, metrics and solvers (#24)

Distance maps, maze texture metrics (river factor, dead ends, bias), chokepoints, more solvers, expressive-range tooling and visibility metrics. These feed the GUI overlays and give generators measurable quality.

| Issue | Topic | Size | References |
|---|---|---|---|
| #85 | **Distance maps and longest-path entrance/exit placement**<br>Any. Output: distance fields. | S | [RogueBasin, The incredible power of Dijkstra maps](https://www.roguebasin.com/index.php/The_Incredible_Power_of_Dijkstra_Maps)<br>[Red Blob Games, Flow field pathfinding](https://www.redblobgames.com/pathfinding/tower-defense/) |
| #86 | **Maze texture metrics: dead ends, river factor, branching, bias, solution ratio**<br>Any. Output: metrics. | S | [Walter D. Pullen, Maze Algorithms](https://www.astrolog.org/labyrnth/algrithm.htm) |
| #87 | **Articulation points and chokepoints**<br>Any. Output: cell/edge sets. | S | – |
| #88 | **More solvers: wall follower, Trémaux, and a random-DFS fairness test**<br>Any. Output: paths and animated exploration. | S | [Gladkov & Pak, *Exploring mazes at random* (2024)](https://arxiv.org/abs/2408.00978) |
| #89 | **Expressive-range tooling: metric histograms across seeds**<br>Any. Output: CSV + plots. | M | [Bazzaz & Cooper, *Level Generation with Constrained Expressive Range* (2025)](https://arxiv.org/abs/2504.05334) |
| #90 | **Visibility and line-of-sight metrics**<br>Square tiles. Output: visibility fields and metrics. | M | [Mériaux, Loría, Dudek, *Dungeon and Visibility World Generator* (2026)](https://arxiv.org/abs/2610.19523) |

## Stunning GUI overhaul, WASM build and GitHub Pages (#25)

Goal: an absolutely stunning egui app with great UX, also running in the browser on GitHub Pages for testing and sharing.

Today the GUI is a single 1393-line `amaze-gui/src/main.rs` with a hard-coded algorithm list and maze-only animation. This epic restructures it, adds a generator registry, a design system, a fast and smooth canvas, a full animation timeline, themes with post effects (TRON neon glow), overlays, compare mode, a command palette, shareable URLs, export, accessibility, and the WASM + Pages pipeline.

| Issue | Topic | Size | References |
|---|---|---|---|
| #91 | **Design direction and UX spec for the GUI overhaul**<br>GUI. Output: spec + mockups in `docs/gui/`. | M | – |
| #92 | **Split `amaze-gui/src/main.rs` into modules**<br>GUI. Output: refactor. | M | – |
| #93 | **Generator registry in the library**<br>Lib + GUI + CLI. Output: registry API. | M | – |
| #94 | **WASM build of the GUI with trunk**<br>GUI. Output: web build. | M | [eframe template (web + native)](https://github.com/emilk/eframe_template) |
| #95 | **GitHub Pages deployment workflow**<br>CI. Output: live demo URL. | S | – |
| #96 | **Design system: style, fonts, icons, tokens, light and dark**<br>GUI. Output: theme module. | M | – |
| #97 | **High-performance, smooth canvas**<br>GUI. Output: canvas widget. | L | – |
| #98 | **Animation timeline for every generator kind**<br>GUI. Output: timeline widget + step renderer. | M | – |
| #99 | **Parameter inspector with live regeneration, explainers and presets**<br>GUI. Output: inspector panel. | M | – |
| #100 | **Themes and post effects: TRON neon, GTA2, blueprint, ink**<br>GUI. Output: theme set + glow pass. | L | – |
| #101 | **Overlays: distance heatmap, solution, dead ends, chokepoints, metrics HUD**<br>GUI. Output: overlay layers. | M | – |
| #102 | **Compare mode: split view across generators**<br>GUI. Output: split view. | M | – |
| #103 | **Command palette, keyboard shortcuts, undo/redo**<br>GUI. Output: palette + history. | M | – |
| #104 | **Shareable URL state on the web**<br>Web. Output: permalinks. | S | – |
| #105 | **Export: PNG, SVG, JSON and Moving AI maps**<br>GUI. Output: exports. | M | – |
| #106 | **Accessibility and responsive layout**<br>GUI. Output: a11y + responsive. | M | – |
| #107 | **Refresh README, ALGORITHMS.md and crate docs**<br>Docs. | S | – |

## Research frontier (arXiv and untried ideas) (#26)

Recent arXiv work that fits a seeded CPU/WASM library, plus ideas for which no prior art was found: hyperbolic and aperiodic (hat monotile) mazes, reaction-diffusion and sandpile mazes, quality-diversity dungeons, evolutionary repair, chunk-local infinite worlds, evolutionary road networks and land-use city growth.

| Issue | Topic | Size | References |
|---|---|---|---|
| #116 | **Fast-forwarded Aldous-Broder**<br>Any topology. Output: uniform perfect mazes. | M | [Tam, Dunson, Duan, *Exact Sampling of Spanning Trees via Fast-forwarded Random Walks* (2024)](https://arxiv.org/abs/2405.03096) |
| #117 | **Balanced region partitioning via spanning trees (zones, biomes, key areas)**<br>Any topology. Output: zone labelling. | M | [Cannon, Duchin, Randall, Rule, *Spanning Trees and Redistricting* (2022)](https://arxiv.org/abs/2210.01401) |
| #118 | **Mazes on hyperbolic tilings**<br>Hyperbolic. Output: perfect mazes in the Poincaré disk. | L | [Celińska-Kopczyńska & Kopczyński, *Generating Tree Structures for Hyperbolic Tessellations* (2021)](https://arxiv.org/abs/2111.12040) |
| #119 | **Mazes on aperiodic tilings (hat monotile, Penrose)**<br>Aperiodic. Output: perfect mazes. | L | [Smith, Myers, Kaplan, Goodman-Strauss, *An aperiodic monotile* (2023)](https://arxiv.org/abs/2303.10798) |
| #120 | **Reaction-diffusion labyrinths**<br>Square (hex possible). Output: organic mazes or caves. | M | [Hagberg & Meron, *From Labyrinthine Patterns to Spiral Turbulence* (1994)](https://arxiv.org/abs/patt-sol/9401002) |
| #121 | **Sandpile, Langton's ant and turmite mazes**<br>Square, hex. Output: unusual mazes and caves. | S | – |
| #122 | **MAP-Elites over lock-and-key dungeon trees**<br>Room graphs on tiles. Output: archive of dungeons. | L | [Viana, Pereira, Toledo, *Illuminating the Space of Dungeon Maps, Locked-door Missions and Enemy Placement Through MAP-Elites* (2022)](https://arxiv.org/abs/2202.09301)<br>[Alvarez et al., *Interactive Constrained MAP-Elites* (2019)](https://arxiv.org/abs/1906.05175) |
| #123 | **Evolutionary level repair**<br>Any tiles. Output: repaired maps. | M | [Bhaumik et al., *Evolutionary Level Repair* (2025)](https://arxiv.org/abs/2506.19359) |
| #124 | **Evolutionary WFC and Markovian WFC**<br>Square. Output: WFC maps optimised for metrics. | M | [Rajesh, Khalifa, Togelius, *Evolutionary Wave Function Collapse* (2026)](https://arxiv.org/abs/2607.02082)<br>[Yiu et al., *A Markovian Framing of WaveFunctionCollapse* (2025)](https://arxiv.org/abs/2509.09919) |
| #125 | **Chunk-local infinite tile worlds**<br>Square. Output: infinite streamed maps. | L | [Najafgholizadeh & Afsharchi, *Infinite Worlds from One Example: What Local Generators Must Share* (2026)](https://arxiv.org/abs/2611.01048) |
| #126 | **Evolutionary road networks (Elite Lanes)**<br>Square / road graphs. Output: road networks. | M | [Morys-Magiera et al., *Elite Lanes: Evolutionary Generation of Realistic Small-Scale Road Networks* (2026)](https://arxiv.org/abs/2603.20964) |
| #127 | **Agent-based land-use city growth**<br>Square tiles. Output: zoned cities over time (animatable). | L | [Lechner et al., *Procedural city modeling* (2025 upload)](https://arxiv.org/abs/2507.18899)<br>[dos Santos, Aranha, de Carvalho, *Agent-based procedural city generation with LUTI models* (2022)](https://arxiv.org/abs/2211.01959) |

## Integrations with the planning-and-search crates (#27)

Use the [planning-and-search crates](https://sunsided.github.io/planning-and-search/) (all `no_std` + `alloc`, so they build for WASM) behind optional cargo features:

- [`heuristic-search`](https://sunsided.github.io/planning-and-search/crates/heuristic-search/) for solvers, including real-time search agents exploring unknown mazes
- [`mapf-search`](https://sunsided.github.io/planning-and-search/crates/mapf-search/) for multi-agent crowds and traffic, and as a consumer of generated Moving AI benchmarks
- [`connector-routing`](https://sunsided.github.io/planning-and-search/crates/connector-routing/) for corridor, street and circuit-trace routing
- [`evolutionary-planning`](https://sunsided.github.io/planning-and-search/crates/evolutionary-planning/) for MAP-Elites and evolutionary search
- [`constraint-search`](https://sunsided.github.io/planning-and-search/crates/constraint-search/) for unique-solution checks and difficulty grading
- [`sampling-planning`](https://sunsided.github.io/planning-and-search/crates/sampling-planning/) for RRT-grown networks

| Issue | Topic | Size | References |
|---|---|---|---|
| #108 | **Moving AI `.map` / `.scen` export and import**<br>Square tiles. Output: benchmark files. | S | [Moving AI benchmark formats](https://movingai.com/benchmarks/formats.html)<br>[mapf-search](https://sunsided.github.io/planning-and-search/crates/mapf-search/) |
| #109 | **Solver backend via `heuristic-search`, including real-time search agents**<br>Any topology. Output: paths + exploration traces. | M | [heuristic-search](https://sunsided.github.io/planning-and-search/crates/heuristic-search/) |
| #110 | **Multi-agent crowds and traffic via `mapf-search`**<br>Square tiles, road graphs. Output: animated multi-agent plans. | L | [mapf-search](https://sunsided.github.io/planning-and-search/crates/mapf-search/) |
| #111 | **Corridor, street and trace routing via `connector-routing`**<br>Square tiles. Output: corridors and traces. | M | [connector-routing](https://sunsided.github.io/planning-and-search/crates/connector-routing/) |
| #112 | **Evolutionary and quality-diversity backend via `evolutionary-planning`**<br>Any. Output: parameter sets / maps optimised for metrics. | M | [evolutionary-planning](https://sunsided.github.io/planning-and-search/crates/evolutionary-planning/) |
| #113 | **Puzzle-grade mazes with `constraint-search`**<br>Any. Output: graded puzzles. | M | [constraint-search](https://sunsided.github.io/planning-and-search/crates/constraint-search/) |
| #114 | **RRT trees from `sampling-planning` as cave and road networks**<br>Continuous, rasterised. Output: branching networks. | S | [sampling-planning](https://sunsided.github.io/planning-and-search/crates/sampling-planning/) |
| #115 | **MAPF difficulty as a generator fitness**<br>Square tiles. Output: difficulty scores, evolved maps. | M | [mapf-search](https://sunsided.github.io/planning-and-search/crates/mapf-search/) |

## Open ideas without prior art

No publication was found for these; they are experiments:

- Sandpile, Langton's ant and turmite mazes (#121). Tried: ant caves work (`AntCaves`). Tiles an ant leaves in any colour but the first become floor, which gives ruined caves full of pillars; plain trails fill solid blobs. Abelian sandpiles were dropped. One source topples into a striking symmetric mandala and several sources into noise, and no height threshold gave corridors.
- Circuit-trace / PCB-routing aesthetics for TRON-style maps (#78).
- Mazes on the hat monotile (#119): the tiling is published, mazes on it are not.
- RRT trees as cave and road networks (#114).
- MAPF difficulty as a generator fitness (#115).

## Considered and not planned

These need large trained models, GPUs or training pipelines, which does not fit a seeded library that runs in WebAssembly:

- PCGRL and PCGRL+ (reinforcement-learning level designers): [arXiv:2408.12525](https://arxiv.org/abs/2408.12525), G-PCGRL [arXiv:2407.10483](https://arxiv.org/abs/2407.10483).
- MarioGPT [arXiv:2302.05981](https://arxiv.org/abs/2302.05981) and text-to-level diffusion [arXiv:2507.00184](https://arxiv.org/abs/2507.00184).
- GAN rooms in graph-grammar dungeons [arXiv:2001.05065](https://arxiv.org/abs/2001.05065) (the grammar half is covered by the cyclic dungeon issue).
- Quantum WFC [arXiv:2312.13853](https://arxiv.org/abs/2312.13853).
- Neural cellular automata [arXiv:2109.05489](https://arxiv.org/abs/2109.05489) and learned repair models [arXiv:2202.10184](https://arxiv.org/abs/2202.10184), [arXiv:2206.05497](https://arxiv.org/abs/2206.05497): possible later with tiny embedded weights.

## Further reading

- [Procedural Content Generation through Quality Diversity](https://arxiv.org/abs/1907.04053) (Gravina et al., 2019), survey.
- [Tree Search vs Optimization Approaches for Map Generation](https://arxiv.org/abs/1903.11678) (Bhaumik et al., 2019).
- [A Configurable Library for Generating and Manipulating Maze Datasets](https://arxiv.org/abs/2309.10498) (Ivanitskiy et al., 2023), useful for comparisons.
- [Red Blob Games: polygonal map generation](https://www.redblobgames.com/maps/mapgen2/).
- [Wilson, Generating random spanning trees more quickly than the cover time](https://doi.org/10.1145/237814.237880) (STOC 1996).
- [DeBroglie](https://github.com/BorisTheBrave/DeBroglie), a production WFC library with path constraints.
- [mapgen](https://docs.rs/mapgen), a Rust port of Wolverson's generators.
- [planning-and-search crates](https://sunsided.github.io/planning-and-search/) used by the integration issues.
