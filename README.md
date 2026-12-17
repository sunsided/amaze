# A maze and dungeon generator

[![crates.io](https://img.shields.io/crates/v/amaze.svg)](https://crates.io/crates/amaze)
[![docs.rs](https://img.shields.io/docsrs/amaze)](https://docs.rs/amaze)
[![CI](https://github.com/sunsided/amaze/actions/workflows/ci.yml/badge.svg)](https://github.com/sunsided/amaze/actions/workflows/ci.yml)
[![codecov](https://codecov.io/gh/sunsided/amaze/graph/badge.svg)](https://codecov.io/gh/sunsided/amaze)
[![MSRV](https://img.shields.io/crates/msrv/amaze)](https://crates.io/crates/amaze)
[![License](https://img.shields.io/crates/l/amaze)](https://github.com/sunsided/amaze#license)
[![unsafe forbidden](https://img.shields.io/badge/unsafe-forbidden-success.svg)](https://github.com/rust-secure-code/safety-dance/)
[![web demo](https://github.com/sunsided/amaze/actions/workflows/pages.yml/badge.svg)](https://sunsided.github.io/amaze/)

A playground for maze and procedural dungeon generation.
Try it in the browser at **[sunsided.github.io/amaze](https://sunsided.github.io/amaze/)**,
or run it locally with `cargo run -p amaze-gui` (native) or `task web:serve` (web).

| Overlays on a maze | Four generators compared |
| --- | --- |
| ![A maze with its distance heatmap and longest path](https://raw.githubusercontent.com/sunsided/amaze/main/docs/gui/overlays.png) | ![Four maze generators side by side in TRON neon](https://raw.githubusercontent.com/sunsided/amaze/main/docs/gui/compare.png) |

| Map themes | Command palette | On a phone |
| --- | --- | --- |
| ![The map theme switcher](https://raw.githubusercontent.com/sunsided/amaze/main/docs/gui/map-themes.png) | ![The command palette finding a theme](https://raw.githubusercontent.com/sunsided/amaze/main/docs/gui/command-palette.png) | ![The app on a narrow screen](https://raw.githubusercontent.com/sunsided/amaze/main/docs/gui/narrow.png) |

## Features

- **Generator registry**: ready-to-run maze, dungeon, cave and city generators, each with a name, a one-line description and a parameter schema, driving the GUI, the CLI and the table in [ALGORITHMS.md](https://github.com/sunsided/amaze/blob/main/ALGORITHMS.md#generators-at-a-glance)
- **Mazes on any topology**: recursive backtracker, growing tree, Kruskal, Prim, true Prim, hunt-and-kill, Wilson, Aldous-Broder and its reverse and fast-forward variants, Houston, recursive and blobby division, origin shift, Eller, sidewinder and binary tree, on square, 8-connected, hex, triangle, polar, Cairo, octagon-square, cube, hyperbolic, Penrose, Townscaper-style, wrapped, masked, layered and weave grids
- **Dungeons and caves**: rooms and mazes, BSP, grid cells, room accretion, TinyKeep, tunnelers, cyclic lock-and-key dungeons, gauntlets of wide rooms, template-path levels, the cathedral, cellular caves, drunkard's walks, diffusion-limited aggregation, Voronoi hives, noise caves, islands, reaction-diffusion and more, plus the classic caverns, rooms, winding walkers and chambers
- **Cities**: block subdivision with arterials, streets and alleys, TRON light cycles, agent-grown and tensor-field road networks, walled towns, circuit boards and land-use growth
- **Pathfinding**: BFS, DFS, A*, dead-end filling, wall follower and Trémaux solvers
- **GUI**: a browser of every generator, a live inspector, a timeline that replays how any map was built, distance, path, dead-end and chokepoint overlays, five map themes, compare mode, a command palette with undo and redo, shareable links and PNG, SVG, JSON and Moving AI export; native and in the browser, down to phone width
- **CLI**: command-line generation with ASCII and image output
- **Search**: A*, bidirectional Dijkstra and an LRTA* real-time agent that learns an unknown maze, on any topology, via [`heuristic-search`](https://sunsided.github.io/planning-and-search/crates/heuristic-search/) (`heuristic-search` feature; see `cargo run -p amaze --example real_time_agent --features heuristic-search`)
- **RRT networks**: branching caves and road networks grown as rapidly-exploring random trees via [`sampling-planning`](https://sunsided.github.io/planning-and-search/crates/sampling-planning/) (`rrt` feature, `amaze::rrt::RrtNetwork`)
- **Routed corridors**: rooms joined by corridors routed all at once with [`connector-routing`](https://sunsided.github.io/planning-and-search/crates/connector-routing/), so they keep apart (`routing` feature, `amaze::dungeon::RoutedRooms`); the same router draws `CircuitBoard` traces
- **Puzzles**: number-path puzzles (Numbrix) whose hidden path is a unicursal labyrinth, with clues pruned while [`constraint-search`](https://sunsided.github.io/planning-and-search/crates/constraint-search/) proves the solution unique (`puzzles` feature; `cargo run -p amaze --example number_path --features puzzles --release`)
- **Crowds and traffic**: collision-free paths for many agents on dungeon floors or city roads with [`mapf-search`](https://sunsided.github.io/planning-and-search/crates/mapf-search/) (PIBT, WHCA* or CBS), interpolated for animation; `Crowd::delay` scores how hard a map is for multi-agent pathfinding (`crowds` feature; `cargo run -p amaze --example crowd --features crowds --release`)
- **Land-use growth**: `LandUseGrowth` grows a village into a zoned town of homes, shops, industry and parks with road and developer agents
- **Infinite worlds**: `InfiniteMaze` generates any chunk of an endless maze on its own, from the seed and the chunk coordinates, and chunks always join up
- **Quality diversity**: MAP-Elites from [`evolutionary-planning`](https://sunsided.github.io/planning-and-search/crates/evolutionary-planning/) searches any registered generator's parameters and seed for maps spread along two measures (open share, dead ends, junctions, and with `crowds` how much 16 PIBT agents delay each other), keeping the best-connected map per cell (`evolve` feature; `cargo run -p amaze --example explore --features evolve --release`). `MissionExplorer` does the same for lock-and-key dungeons, spread along rooms, locks and linearity, and `LevelRepair` joins disconnected maps with the fewest tile edits; `SampleEvolver` evolves the input sample of overlapping WFC towards a floor share; `RoadExplorer` spreads lattice road networks from trees to grids by redundancy
- **Zones**: connected zones of nearly equal size cut from random spanning trees, for biomes, difficulty bands or lock-and-key areas on any topology (`amaze::zones::partition`; `cargo run -p amaze --example zones --release`)
- **Benchmarks**: Moving AI `.map` and `.scen` export and import (`moving-ai` feature), so any generated map can serve as a pathfinding or MAPF benchmark
- **Embedded**: `no_std` with `default-features = false`; the `alloc` feature brings back nearly everything, and with no allocator at all `amaze::fixed` carves and analyses small square mazes on caller-provided buffers, integer only (it builds for AVR)

## Example Usage

### GUI

Example GUI usage (default style, seed, and size):

```bash
task example:gui
```

The GUI supports:
- **Browsing** every registered generator by kind, with search
- **Live parameters**: size, seed and each generator's own parameters regenerate the map as you edit them
- **Click-to-select** start and goal cells, with the route between them
- **Pan and zoom** by dragging, scrolling or pinching, with a minimap
- **Animation**: a timeline replays how the map was built, with play, pause, step, scrub and speed
- **Overlays**: distance heatmap, longest path, dead ends, chokepoints and a metrics HUD
- **Map themes**: Blueprint, Ink, TRON neon, top-down streets and Classic
- **Compare mode**: two to four generators side by side under one camera (C)
- **Command palette** (Ctrl+K), keyboard shortcuts (?) and undo and redo of generator, seed and parameter changes
- **Sharing and export**: the address bar holds a link to the current map; export it as PNG, SVG, JSON or a Moving AI map

### CLI - Mazes

Example CLI usage (default style, seed, and size):

```bash
task example:cli
```

Example output:

```text
╷╶───┬╴┌─┬╴┌─┐┌┐
└───┐├┐│╷└─┴╴└┘│
╶─┬┐│╵└┤├┐┌───┐│
┌─┘╵└─┐└┘│└┐┌┐└┤
└─┐┌──┘╶┬┘┌┤╵└─┘
┌┐│└───┐│┌┘│┌──┐
│└┘┌┐┌┐││└┐╵│┌┐│
├──┘└┘└┘└┐└─┘│││
└┐╷┌─┬┐┌┐└┐┌─┘└┤
╷│└┘┌┘└┘│┌┘│┌┐╶┘
│└─┐└─┐╶┘│┌┘││┌┐
├┬┐└─┐│┌─┘└─┘├┘│
│││┌┐│││┌┐╷┌┐│┌┘
││╵│└┘└┴┘└┤││╵└┐
│└┐└┐┌───┐╵│└──┤
└╴└─┴┘╶──┴─┘╶──┘
```

`gen --algorithm` takes the classic generators (`recursive-backtracker`, `growing-tree`,
`growing-tree-mixed`, `kruskal`, `eller`, `wilson`, `hunt-and-kill`, `sidewinder`,
`binary-tree`, `prim` and, with the default `generators-hex` feature, `hex-recursive-backtracker`,
`hex-growing-tree` and `hex-aldous-broder`) and the id of any maze in `list`, such as
`aldous-broder` or `houston`. `range --algorithm` takes any maze id in `list` as well:

```bash
cargo run --package amaze-cli -- gen --algorithm houston --seed 7 --width 16 --height 16
```

Alternatively, you can generate a PPM image using:

```bash
task example:ppm
```

### CLI - Registry and benchmarks

`list` prints every registered generator with its parameters. `movingai` writes a
generated map in the [Moving AI format](https://movingai.com/benchmarks/formats.html),
and with `--scen N` also N random start and goal pairs with their optimal octile lengths:

```bash
cargo run --package amaze-cli -- list
cargo run --package amaze-cli -- movingai bsp-dungeon --seed 7 --scen 100 > bsp-dungeon.map
```

In the library, enable the `moving-ai` feature and use `amaze::moving_ai::MovingAiMap`
(from a `DungeonGrid`, `CityGrid` or `PassabilityGrid`) and `Scenario`.

### CLI - Dungeons

Generate dungeons using the `gen-dungeon` subcommand:

```bash
# Generate a rooms-style dungeon
cargo run --package amaze-cli -- gen-dungeon --type rooms --seed 42 --width 30 --height 20 --floor-count 100

# Generate organic caverns
cargo run --package amaze-cli -- gen-dungeon --type caverns --seed 123 --width 25 --height 15 --floor-count 80

# Generate winding corridors with rooms
cargo run --package amaze-cli -- gen-dungeon --type winding --seed 999 --width 30 --height 20 --floor-count 120 --winding-probability 80
```

Besides the classic types `rooms`, `caverns`, `winding` and `chambers`, `--type` takes the id
of any dungeon or cave in `list`, such as `bsp-dungeon` or `caves`, run with its default
parameters; `--floor-count` and the walk options apply to the classic walk types only.

Example dungeon output (rooms type):
```text
       ##########
      #..........####
      #..............#
      #..............#
      #..............#
      #..............#
      #..............#
      #..............#
      #.............E#
      #..........####
       ##########
```

Legend:
- `#` = Wall
- `.` = Floor
- `E` = Exit
- ` ` = Empty space

## License

Licensed under any of

- European Union Public Licence 1.2 ([LICENSE-EUPL](https://github.com/sunsided/amaze/blob/main/LICENSE-EUPL)),
- MIT license ([LICENSE-MIT](https://github.com/sunsided/amaze/blob/main/LICENSE-MIT)), or
- Apache License 2.0 ([LICENSE-APACHE](https://github.com/sunsided/amaze/blob/main/LICENSE-APACHE)),

at your option (`EUPL-1.2 OR MIT OR Apache-2.0`). The examples in `amaze/examples/` are
public domain (`CC0-1.0`), so you can copy them into anything.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion
in this work by you shall be licensed as above, without any additional terms or conditions.
