//! Perfect-maze generators that carve into a [`FixedMaze`] without allocating.
//!
//! Each generator closes every passage first and then carves a spanning tree, so every
//! cell is reachable from every other by exactly one path. A cell counts as visited once
//! it has a passage (or is the cell the generator started from), so most of them need no
//! memory beyond the maze itself; [`recursive_backtracker`] and [`wilson`] also take a
//! scratch slice of [`FixedMaze::bytes_needed`] bytes for two-bit directions.

use super::{FixedMaze, FixedRng, below, get_pair, set_pair};

/// Carves a maze by a depth-first random walk that backs up at dead ends: long, winding
/// corridors with few branches.
///
/// Instead of a stack, `scratch` keeps the direction back to each cell's parent, two bits
/// per cell.
///
/// # Panics
///
/// Panics when `scratch` is shorter than [`FixedMaze::bytes_needed`].
pub fn recursive_backtracker(maze: &mut FixedMaze, rng: &mut impl FixedRng, scratch: &mut [u8]) {
    assert!(
        scratch.len() >= FixedMaze::bytes_needed(maze.width(), maze.height()),
        "scratch is shorter than FixedMaze::bytes_needed"
    );
    maze.clear();

    let start = below(rng, maze.cell_count());
    let mut cell = start;
    loop {
        if let Some(next) = random_adjacent(maze, cell, rng, |m, c| !is_visited(m, start, c)) {
            maze.open(cell, next);
            set_pair(scratch, next, maze.direction(next, cell).unwrap_or(0));
            cell = next;
        } else if cell == start {
            break;
        } else {
            let Some(parent) = maze.adjacent(cell, get_pair(scratch, cell)) else {
                break;
            };
            cell = parent;
        }
    }
}

/// Carves a maze by random walks; whenever a walk gets stuck, it hunts row by row for an
/// unvisited cell next to a visited one and starts over from there.
///
/// Needs no scratch memory; the hunts make it slower than [`recursive_backtracker`].
pub fn hunt_and_kill(maze: &mut FixedMaze, rng: &mut impl FixedRng) {
    maze.clear();

    let start = below(rng, maze.cell_count());
    let mut cell = start;
    loop {
        if let Some(next) = random_adjacent(maze, cell, rng, |m, c| !is_visited(m, start, c)) {
            maze.open(cell, next);
            cell = next;
        } else if let Some((found, visited)) = hunt(maze, start, rng) {
            maze.open(found, visited);
            cell = found;
        } else {
            break;
        }
    }
}

/// Carves a maze in which every cell opens north or west at random: fast and memoryless,
/// with two straight corridors along the top row and the left column.
pub fn binary_tree(maze: &mut FixedMaze, rng: &mut impl FixedRng) {
    maze.clear();

    for cell in 0..maze.cell_count() {
        // The adjacent cells with a smaller index are the ones north and west.
        if let Some(next) = random_adjacent(maze, cell, rng, |_, c| c < cell) {
            maze.open(cell, next);
        }
    }
}

/// Carves a maze row by row: runs of cells joined eastwards, each closed by one passage
/// north from a random cell of the run. The top row is a single corridor.
pub fn sidewinder(maze: &mut FixedMaze, rng: &mut impl FixedRng) {
    maze.clear();

    let width = maze.width();
    for y in 0..maze.height() {
        let row = y * width;
        let mut run_start = row;
        for x in 0..width {
            let cell = row + x;
            let at_east_edge = x + 1 == width;
            let closes_run = y > 0 && (at_east_edge || rng.next_u16() >> 15 == 1);
            if closes_run {
                let chosen = run_start + below(rng, cell - run_start + 1);
                maze.open(chosen, chosen - width);
                run_start = cell + 1;
            } else if !at_east_edge {
                maze.open(cell, cell + 1);
            }
        }
    }
}

/// Carves a maze by one unbiased random walk that opens a passage whenever it enters an
/// unvisited cell: a uniform spanning tree, but slow to finish the last cells.
///
/// Runs until the walk has visited every cell, so it never ends when `rng` repeats a
/// short cycle that keeps the walk in one part of the grid (a stuck or zero-seeded
/// generator, say).
pub fn aldous_broder(maze: &mut FixedMaze, rng: &mut impl FixedRng) {
    maze.clear();

    let start = below(rng, maze.cell_count());
    let mut remaining = maze.cell_count() - 1;
    let mut cell = start;
    while remaining > 0 {
        let Some(next) = random_adjacent(maze, cell, rng, |_, _| true) else {
            break;
        };
        if !is_visited(maze, start, next) {
            maze.open(cell, next);
            remaining -= 1;
        }

        cell = next;
    }
}

/// Carves a maze from loop-erased random walks that each end on the tree built so far: a
/// uniform spanning tree, faster than [`aldous_broder`] once the tree has grown.
///
/// Runs until each walk reaches the tree, so it never ends when `rng` repeats a
/// short cycle that keeps a walk in one part of the grid (a stuck or zero-seeded
/// generator, say).
///
/// `scratch` keeps the direction each walk last left every cell by, two bits per cell;
/// overwriting it on revisits is what erases the loops.
///
/// # Panics
///
/// Panics when `scratch` is shorter than [`FixedMaze::bytes_needed`].
pub fn wilson(maze: &mut FixedMaze, rng: &mut impl FixedRng, scratch: &mut [u8]) {
    assert!(
        scratch.len() >= FixedMaze::bytes_needed(maze.width(), maze.height()),
        "scratch is shorter than FixedMaze::bytes_needed"
    );
    maze.clear();

    let root = below(rng, maze.cell_count());
    for cell in 0..maze.cell_count() {
        if !is_visited(maze, root, cell) {
            let end = walk_to_tree(maze, root, cell, rng, scratch);
            carve_walk(maze, cell, end, scratch);
        }
    }
}

/// Walks at random from `from` until it reaches the tree, recording in `scratch` the
/// direction it last left each cell by, and returns the tree cell it reached.
fn walk_to_tree(
    maze: &FixedMaze,
    root: u8,
    from: u8,
    rng: &mut impl FixedRng,
    scratch: &mut [u8],
) -> u8 {
    let mut cell = from;
    while !is_visited(maze, root, cell) {
        let Some(next) = random_adjacent(maze, cell, rng, |_, _| true) else {
            break;
        };
        set_pair(scratch, cell, maze.direction(cell, next).unwrap_or(0));
        cell = next;
    }

    cell
}

/// Opens the loop-erased walk from `from` to `end` that `scratch` records.
fn carve_walk(maze: &mut FixedMaze, from: u8, end: u8, scratch: &[u8]) {
    let mut cell = from;
    while cell != end {
        let Some(next) = maze.adjacent(cell, get_pair(scratch, cell)) else {
            break;
        };
        maze.open(cell, next);
        cell = next;
    }
}

/// Finds the first unvisited cell, row by row, that has a visited cell next to it, and
/// returns it with a random one of those visited cells.
fn hunt(maze: &FixedMaze, start: u8, rng: &mut impl FixedRng) -> Option<(u8, u8)> {
    (0..maze.cell_count())
        .filter(|&cell| !is_visited(maze, start, cell))
        .find_map(|cell| {
            random_adjacent(maze, cell, rng, |m, c| is_visited(m, start, c))
                .map(|visited| (cell, visited))
        })
}

/// Returns whether a generator has reached `cell`: it has a passage or is `start`.
fn is_visited(maze: &FixedMaze, start: u8, cell: u8) -> bool {
    cell == start || maze.degree(cell) > 0
}

/// Returns a random cell next to `cell` on the grid for which `pick` holds, or `None`
/// when there is none.
fn random_adjacent(
    maze: &FixedMaze,
    cell: u8,
    rng: &mut impl FixedRng,
    pick: impl Fn(&FixedMaze, u8) -> bool,
) -> Option<u8> {
    let count = maze
        .adjacent_cells(cell)
        .filter(|&c| pick(maze, c))
        .fold(0, |count, _| count + 1);
    if count == 0 {
        return None;
    }

    let chosen = below(rng, count);
    maze.adjacent_cells(cell)
        .filter(|&c| pick(maze, c))
        .nth(usize::from(chosen))
}
