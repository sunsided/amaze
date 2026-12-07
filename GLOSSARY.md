# amaze

The vocabulary of amaze, a playground that generates, solves and analyses mazes, tile
dungeons, caves and cities on many kinds of grids.

## Grids

**Cell**:
One place on a maze grid; the unit that passages join.
_Avoid_: Node, vertex, square (a square is one cell shape)

**Topology**:
The shape of a grid: which cells exist, how many sides each has, and which cell lies
across each side.
_Avoid_: Grid type, lattice, connectivity

**Slot**:
One side of a cell, numbered in a fixed order; it either faces a neighbour or the grid's
edge.
_Avoid_: Direction (only square and hex grids have compass directions), edge

**Passage**:
An open slot between two neighbouring cells; the absence of a wall.
_Avoid_: Link, edge, corridor (a corridor is a run of floor tiles)

**Wall**:
A closed slot between two cells, or between a cell and the grid's edge.
_Avoid_: Barrier, blocked edge

**Mask**:
A choice of which cells of a topology take part, so a maze fills an arbitrary shape.

**Wrap**:
A topology whose opposite edges join, as on a torus, a Möbius strip or a Klein bottle.

**Portal**:
A passage that joins two distant cells.
_Avoid_: Teleporter, wormhole

**Crossing**:
A place where one passage runs under another, as in a weave maze.
_Avoid_: Bridge, overpass

**Layer**:
One floor of a stacked, multi-level grid.
_Avoid_: Level (a level is a playable map)

## Mazes

**Maze**:
A topology whose slots are each a passage or a wall, carved so that every cell in use
connects to every other.

**Perfect maze**:
A maze with exactly one route between any two cells: a spanning tree of its cells.
_Avoid_: Simple maze, tree maze

**Braid maze**:
A maze with loops and few or no dead ends, so more than one route joins some cells.
_Avoid_: Imperfect maze, multiply connected maze

**Labyrinth**:
A maze with a single path and no branches, which walks every cell once.
_Avoid_: Unicursal maze (accepted as a synonym in prose)

**Dead end**:
A cell or floor tile with exactly one way out.
_Avoid_: Cul-de-sac

**Braiding**:
Removing dead ends from a maze by opening walls, which adds loops.

**Sparseness**:
The share of a maze's cells filled back in solid by repeatedly closing dead ends.

**River factor**:
How long and winding a maze's passages are before they branch.

## Tile maps

**Tile**:
One square of a dungeon, cave or city map, with one kind such as floor, wall or water.
_Avoid_: Cell (cells belong to mazes)

**Floor**:
A tile that can be walked on.
_Avoid_: Ground, open tile

**Wall tile**:
A tile that cannot be walked on or seen through. Say "wall tile" when "wall" could mean a
maze wall.

**Dungeon**:
A tile map of rooms and corridors.
_Avoid_: Level, map (map covers every kind)

**Cave**:
A tile map of irregular, organic open areas with no rooms.
_Avoid_: Cavern (Caverns is the name of one walk generator)

**Room**:
A bounded area of floor in a dungeon, entered through doors or corridor ends.
_Avoid_: Chamber (Chambers is the name of one generator)

**Corridor**:
A narrow run of floor joining rooms.
_Avoid_: Passage (a passage joins maze cells), hallway

**Exit**:
The floor tile a dungeon or cave marks as the way out.

**Prefab**:
A hand-made piece of map stamped into a generated one.
_Avoid_: Vault, template (a template is one room layout in a template level)

**Lock and key**:
A door that needs a key placed earlier on the route, which shapes the order a level is
played in.

## Cities

**City**:
A tile map of roads, blocks, lots and buildings.

**Road class**:
The rank of a road: highway, arterial, street or alley.
_Avoid_: Road type

**Block**:
An area enclosed by roads.

**Lot**:
A piece of a block that holds one building or park.
_Avoid_: Parcel, plot

**Zone**:
The land use of a lot: residential, commercial, industrial or park.

**Ward**:
A district of a walled town.

## Generation

**Generator**:
A named, seeded procedure that builds one kind of map.
_Avoid_: Algorithm (a generator may combine several), builder

**Category**:
The kind of map a generator builds: maze, dungeon or city.

**Seed**:
The number that fixes every random choice, so the same seed and settings give the same
map.

**Settings**:
The size, seed and generator parameters that together fix one map.
_Avoid_: Config, options

**Generation step**:
One recorded change made while a map is built, replayed to animate the generation.
_Avoid_: Frame, event

**Post-processing**:
A pass that changes a finished maze or map, such as braiding or adding rooms.

## Analysis and solving

**Start** and **goal**:
The two cells or tiles a route joins.
_Avoid_: Source and target, begin and end

**Route**:
A sequence of neighbouring cells or floor tiles from start to goal.
_Avoid_: Path in prose, solution (a solution is the shortest route)

**Solver**:
A procedure that finds a route through a maze or map.
_Avoid_: Pathfinder

**Distance map**:
Each cell's or tile's step count from one origin.
_Avoid_: Heat map (that is how it is drawn), flow field

**Chokepoint**:
A cell or tile whose removal disconnects the map, so every route between its two sides
passes through it.
_Avoid_: Bottleneck, articulation point (accepted in technical prose)

**Scenario**:
A start and goal pair with its known shortest route length, for path-finding benchmarks.
_Avoid_: Query, test case

**Crowd**:
Many agents moving at once without colliding, each with its own start and goal.
_Avoid_: Swarm, fleet
