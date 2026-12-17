//! ASCII room templates for template-path levels.

use crate::collections::VecDeque;
use crate::prelude_alloc::*;
use rand::RngExt;
use rand::rngs::StdRng;

/// Width of every template in tiles.
pub(super) const WIDTH: usize = 10;

/// Height of every template in tiles.
pub(super) const HEIGHT: usize = 8;

/// Side bit for an exit at the top.
pub(super) const NORTH: u8 = 1;

/// Side bit for an exit on the right.
pub(super) const EAST: u8 = 2;

/// Side bit for an exit at the bottom.
pub(super) const SOUTH: u8 = 4;

/// Side bit for an exit on the left.
pub(super) const WEST: u8 = 8;

/// The room templates, `WIDTH` × `HEIGHT` each: `#` is solid, `.` floor, `?` a chunk that
/// may become solid, `x` an exit that opens only when the room needs that side. Exits sit
/// at the middle two tiles of a side, so neighbouring rooms' exits meet.
pub(super) const TEMPLATES: [&str; 6] = [
    "####xx####\n\
     #........#\n\
     #..?..?..#\n\
     x........x\n\
     x........x\n\
     #..?..?..#\n\
     #........#\n\
     ####xx####",
    "####xx####\n\
     #........#\n\
     #.##..##.#\n\
     x...??...x\n\
     x...??...x\n\
     #.##..##.#\n\
     #........#\n\
     ####xx####",
    "##########\n\
     #????????#\n\
     #........#\n\
     x........x\n\
     x........x\n\
     #........#\n\
     #????????#\n\
     ##########",
    "####xx####\n\
     #??....??#\n\
     #??....??#\n\
     #?......?#\n\
     #?......?#\n\
     #??....??#\n\
     #??....??#\n\
     ####xx####",
    "####xx####\n\
     #..??....#\n\
     #.#....?.#\n\
     x...##...x\n\
     x..?##...x\n\
     #.?....#.#\n\
     #....??..#\n\
     ####xx####",
    "####xx####\n\
     ###....###\n\
     ##......##\n\
     x...??...x\n\
     x...??...x\n\
     ##......##\n\
     ###....###\n\
     ####xx####",
];

/// Returns the rows of `template` as bytes.
pub(super) fn rows(template: &str) -> Vec<&[u8]> {
    template
        .lines()
        .map(|line| line.trim().as_bytes())
        .collect()
}

/// Returns the side an exit tile at `(x, y)` belongs to.
pub(super) const fn side_of(x: usize, y: usize) -> u8 {
    if y == 0 {
        NORTH
    } else if y == HEIGHT - 1 {
        SOUTH
    } else if x == 0 {
        WEST
    } else {
        EAST
    }
}

/// Returns the sides `template` can open.
pub(super) fn sides(template: &str) -> u8 {
    let mut sides = 0;
    for (y, row) in rows(template).iter().enumerate() {
        for (x, &tile) in row.iter().enumerate() {
            if tile == b'x' {
                sides |= side_of(x, y);
            }
        }
    }

    sides
}

/// Returns which tiles of `template` are floor, row by row, with the exits on `open` sides
/// opened and each chunk made solid at random unless that would split the room's floor.
pub(super) fn instantiate(template: &str, open: u8, rng: &mut StdRng) -> Vec<bool> {
    let mut floor = Vec::with_capacity(WIDTH * HEIGHT);
    let mut chunks = Vec::new();
    for (y, row) in rows(template).iter().enumerate() {
        for (x, &tile) in row.iter().enumerate() {
            if tile == b'?' {
                chunks.push(y * WIDTH + x);
            }

            floor.push(match tile {
                b'.' | b'?' => true,
                b'x' => open & side_of(x, y) != 0,
                _ => false,
            });
        }
    }

    for chunk in chunks {
        if rng.random_bool(0.5) {
            floor[chunk] = false;
            if !is_connected(&floor) {
                floor[chunk] = true;
            }
        }
    }

    floor
}

/// Returns whether the floor tiles of a template form one region through edge neighbours.
pub(super) fn is_connected(floor: &[bool]) -> bool {
    let Some(start) = floor.iter().position(|&f| f) else {
        return true;
    };

    let mut seen = vec![false; floor.len()];
    seen[start] = true;
    let mut queue = VecDeque::from([start]);
    let mut count = 0;
    while let Some(tile) = queue.pop_front() {
        count += 1;
        let (x, y) = (tile % WIDTH, tile / WIDTH);
        let neighbours = [
            (x > 0).then(|| tile - 1),
            (x + 1 < WIDTH).then(|| tile + 1),
            (y > 0).then(|| tile - WIDTH),
            (y + 1 < HEIGHT).then(|| tile + WIDTH),
        ];
        for next in neighbours.into_iter().flatten() {
            if floor[next] && !seen[next] {
                seen[next] = true;
                queue.push_back(next);
            }
        }
    }

    count == floor.iter().filter(|&&f| f).count()
}
