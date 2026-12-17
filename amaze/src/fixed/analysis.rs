//! Distances, diameter, bridges and shortcut loops on a [`FixedMaze`], integer only.
//!
//! The searches flood the maze level by level into a caller-provided distance buffer of
//! at least [`FixedMaze::cell_count`] bytes instead of keeping a queue: each level is one
//! pass over the cells, so a search costs O(cells × levels) time and no memory beyond the
//! buffer.

use super::{FixedMaze, FixedRng, UNREACHED, below};

/// Fills `dist` with the number of passages from `from` to each cell, [`UNREACHED`] for
/// cells it cannot reach, and returns a cell farthest from `from`.
///
/// # Panics
///
/// Panics when `dist` is shorter than [`FixedMaze::cell_count`].
pub fn distances(maze: &FixedMaze, from: u8, dist: &mut [u8]) -> u8 {
    flood(maze, from, dist, UNREACHED - 1)
}

/// Returns two cells far apart, the second at the end of a longest path from the first,
/// and leaves the distances from the first in `dist`.
///
/// The double sweep finds the exact diameter of a perfect maze; with loops it is a close
/// lower bound.
///
/// # Panics
///
/// Panics when `dist` is shorter than [`FixedMaze::cell_count`].
pub fn diameter(maze: &FixedMaze, dist: &mut [u8]) -> (u8, u8) {
    let first = distances(maze, 0, dist);
    let second = distances(maze, first, dist);

    (first, second)
}

/// Calls `found(a, b, smaller_side)` for each bridge: an open passage `a`–`b`, `a < b`,
/// whose removal splits the cells reachable through it in two. `smaller_side` counts the
/// cells on the smaller side.
///
/// Each passage costs up to two searches, so this is O(passages × cells × levels); fine
/// for a few dozen cells. Leaves `dist` with scratch values.
///
/// # Panics
///
/// Panics when `dist` is shorter than [`FixedMaze::cell_count`].
pub fn bridges(maze: &mut FixedMaze, dist: &mut [u8], mut found: impl FnMut(u8, u8, u8)) {
    for a in 0..maze.cell_count() {
        // East and south cover every passage once, with `a` the smaller index.
        for direction in [1, 2] {
            let Some(b) = maze.adjacent(a, direction) else {
                continue;
            };
            if !maze.is_open(a, b) {
                continue;
            }

            if let Some(smaller_side) = bridge_split(maze, a, b, dist) {
                found(a, b, smaller_side);
            }
        }
    }
}

/// Opens up to `count` closed walls between cells that already have passages, choosing
/// walls at random and keeping only those whose sides are more than `min_detour`
/// passages apart, so every loop is a real shortcut; returns how many it opened.
///
/// Gives up after `4 × cell_count` tries, so a small maze may get fewer loops than
/// asked for. Leaves `dist` with scratch values.
///
/// # Panics
///
/// Panics when `dist` is shorter than [`FixedMaze::cell_count`].
pub fn add_shortcuts(
    maze: &mut FixedMaze,
    rng: &mut impl FixedRng,
    count: u8,
    min_detour: u8,
    dist: &mut [u8],
) -> u8 {
    let mut opened = 0;
    let tries = u16::from(maze.cell_count()) * 4;
    for _ in 0..tries {
        if opened == count {
            break;
        }

        let Some((a, b)) = random_closed_wall(maze, rng) else {
            continue;
        };
        if is_shortcut(maze, a, b, min_detour, dist) {
            maze.open(a, b);
            opened += 1;
        }
    }

    opened
}

/// Returns a random closed wall between two adjacent cells, or `None` when the cell
/// drawn has no closed wall.
fn random_closed_wall(maze: &FixedMaze, rng: &mut impl FixedRng) -> Option<(u8, u8)> {
    let a = below(rng, maze.cell_count());
    let b = maze.adjacent(a, below(rng, 4))?;

    (!maze.is_open(a, b)).then_some((a, b))
}

/// Returns whether opening the wall `a`–`b` joins two cells with passages that are
/// connected and more than `min_detour` passages apart.
fn is_shortcut(maze: &FixedMaze, a: u8, b: u8, min_detour: u8, dist: &mut [u8]) -> bool {
    if maze.degree(a) == 0 || maze.degree(b) == 0 {
        return false;
    }

    flood(maze, a, dist, min_detour);
    dist[usize::from(b)] == UNREACHED && reaches(maze, a, b, dist)
}

/// Returns whether `b` is reachable from `a` at all, reusing `dist` for the search.
fn reaches(maze: &FixedMaze, a: u8, b: u8, dist: &mut [u8]) -> bool {
    distances(maze, a, dist);
    dist[usize::from(b)] != UNREACHED
}

/// Closes the open passage `a`–`b` for a moment and returns the size of the smaller of
/// the two parts it leaves, or `None` when `a` and `b` stay connected.
fn bridge_split(maze: &mut FixedMaze, a: u8, b: u8, dist: &mut [u8]) -> Option<u8> {
    maze.close(a, b);
    distances(maze, a, dist);
    let split = dist[usize::from(b)] == UNREACHED;
    let side_a = reached(maze, dist);
    let smaller = split.then(|| {
        distances(maze, b, dist);
        side_a.min(reached(maze, dist))
    });
    maze.open(a, b);

    smaller
}

/// Returns how many cells the last search reached.
fn reached(maze: &FixedMaze, dist: &[u8]) -> u8 {
    let cells = &dist[..usize::from(maze.cell_count())];

    // At most 255 cells, so the count fits.
    cells
        .iter()
        .filter(|&&d| d != UNREACHED)
        .fold(0, |count, _| count + 1)
}

/// Floods from `from` up to `limit` passages deep, filling `dist` as [`distances`] does
/// with cells beyond the limit left [`UNREACHED`], and returns a farthest cell reached.
fn flood(maze: &FixedMaze, from: u8, dist: &mut [u8], limit: u8) -> u8 {
    let cells = maze.cell_count();
    assert!(
        dist.len() >= usize::from(cells),
        "dist is shorter than the cell count"
    );
    dist[..usize::from(cells)].fill(UNREACHED);
    dist[usize::from(from)] = 0;

    let mut farthest = from;
    let mut level = 0;
    while level < limit {
        let Some(reached) = expand_level(maze, dist, level) else {
            break;
        };
        farthest = reached;
        level += 1;
    }

    farthest
}

/// Gives every unreached neighbour of the cells at distance `level` the distance
/// `level + 1`, and returns one of them, or `None` when there was none.
fn expand_level(maze: &FixedMaze, dist: &mut [u8], level: u8) -> Option<u8> {
    let mut last = None;
    for cell in 0..maze.cell_count() {
        if dist[usize::from(cell)] != level {
            continue;
        }

        for next in maze.neighbours(cell) {
            if dist[usize::from(next)] == UNREACHED {
                dist[usize::from(next)] = level + 1;
                last = Some(next);
            }
        }
    }

    last
}
