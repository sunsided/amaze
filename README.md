# A maze and dungeon generator

[![web demo](https://github.com/sunsided/amaze/actions/workflows/pages.yml/badge.svg)](https://sunsided.github.io/amaze/)

A playground for maze and procedural dungeon generation.
Try it in the browser at **[sunsided.github.io/amaze](https://sunsided.github.io/amaze/)**,
or run it locally with `cargo run -p amaze-gui` (native) or `task web:serve` (web).

### Maze Mode

| Hex Mazes | Rectangular Mazes |
| --- | --- |
| ![Hexagonal maze generation in the GUI](docs/gui-hex.png) | ![Rectangular maze generation in the GUI](docs/gui.png) |

### Dungeon Mode

![Rooms-type Dungeon generation in the GUI](docs/gui-dungeon.png)

## Features

- **Maze Generation**: 8 different perfect maze algorithms (recursive backtracker, growing tree, Kruskal, Eller, Wilson, hunt-and-kill, sidewinder, binary tree)
- **Dungeon Generation**: 3 procedural dungeon types (caverns, rooms, winding)
- **Pathfinding**: BFS, DFS, A*, and dead-end filling solvers
- **GUI**: Interactive visualization with pan/zoom, pathfinding overlay, and mode switching
- **CLI**: Command-line generation with ASCII and image output
- **Animation**: Progressive rendering support for both mazes and dungeons
- **Search**: A*, bidirectional Dijkstra and an LRTA* real-time agent that learns an unknown maze, on any topology, via [`heuristic-search`](https://sunsided.github.io/planning-and-search/crates/heuristic-search/) (`heuristic-search` feature; see `cargo run -p amaze --example real_time_agent --features heuristic-search`)
- **RRT networks**: branching caves and road networks grown as rapidly-exploring random trees via [`sampling-planning`](https://sunsided.github.io/planning-and-search/crates/sampling-planning/) (`rrt` feature, `amaze::rrt::RrtNetwork`)
- **Routed corridors**: rooms joined by corridors routed all at once with [`connector-routing`](https://sunsided.github.io/planning-and-search/crates/connector-routing/), so they keep apart (`routing` feature, needs Rust 1.86, `amaze::dungeon::RoutedRooms`); the same router draws `CircuitBoard` traces
- **Puzzles**: number-path puzzles (Numbrix) whose hidden path is a unicursal labyrinth, with clues pruned while [`constraint-search`](https://sunsided.github.io/planning-and-search/crates/constraint-search/) proves the solution unique (`puzzles` feature; `cargo run -p amaze --example number_path --features puzzles --release`)
- **Crowds and traffic**: collision-free paths for many agents on dungeon floors or city roads with [`mapf-search`](https://sunsided.github.io/planning-and-search/crates/mapf-search/) (PIBT, WHCA* or CBS), interpolated for animation; `Crowd::delay` scores how hard a map is for multi-agent pathfinding (`crowds` feature; `cargo run -p amaze --example crowd --features crowds --release`)
- **Land-use growth**: `LandUseGrowth` grows a village into a zoned town of homes, shops, industry and parks with road and developer agents
- **Infinite worlds**: `InfiniteMaze` generates any chunk of an endless maze on its own, from the seed and the chunk coordinates, and chunks always join up
- **Quality diversity**: MAP-Elites from [`evolutionary-planning`](https://sunsided.github.io/planning-and-search/crates/evolutionary-planning/) searches any registered generator's parameters and seed for maps spread along two measures (open share, dead ends, junctions, and with `crowds` how much 16 PIBT agents delay each other), keeping the best-connected map per cell (`evolve` feature; `cargo run -p amaze --example explore --features evolve --release`). `MissionExplorer` does the same for lock-and-key dungeons, spread along rooms, locks and linearity, and `LevelRepair` joins disconnected maps with the fewest tile edits; `SampleEvolver` evolves the input sample of overlapping WFC towards a floor share; `RoadExplorer` spreads lattice road networks from trees to grids by redundancy
- **Zones**: connected zones of nearly equal size cut from random spanning trees, for biomes, difficulty bands or lock-and-key areas on any topology (`amaze::zones::partition`; `cargo run -p amaze --example zones --release`)
- **Benchmarks**: Moving AI `.map` and `.scen` export and import (`moving-ai` feature), so any generated map can serve as a pathfinding or MAPF benchmark

## Example Usage

### GUI

Example GUI usage (default style, seed, and size):

```bash
task example:gui
```

The GUI supports:
- **Mode switching** between maze and dungeon generation
- **Interactive controls** for algorithm/type selection, seed, dimensions
- **Click-to-select** start/end points for pathfinding
- **Pan/zoom** with middle mouse and scroll wheel
- **Live pathfinding** visualization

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
