//! Writes a maze on a Penrose rhombus tiling as an SVG.
//!
//! Run with `cargo run -p amaze --example penrose --release > penrose.svg`.

use amaze::generators::{MazeGenerator, RecursiveBacktracker};
use amaze::topology::{MeshTopology, Topology};
use std::fmt::Write as _;

/// Carves a recursive-backtracker maze on six deflations of the Penrose wheel and prints its
/// walls.
fn main() {
    let maze = RecursiveBacktracker::new(5).generate(MeshTopology::penrose(6));
    let tiling = maze.topology();
    let mut path = String::new();
    for cell in tiling.cells() {
        let corners = tiling.cell_polygon(cell);
        let open_neighbours: Vec<_> = maze.open_neighbours(cell).collect();
        for slot in 0..tiling.slot_count(cell) {
            let neighbour = tiling.neighbour(cell, slot);
            let open = neighbour.is_some_and(|n| open_neighbours.contains(&n));
            // Draw each shared wall once, from the cell with the smaller id.
            if open || neighbour.is_some_and(|n| n < cell) {
                continue;
            }

            let (a, b) = (corners[slot], corners[(slot + 1) % corners.len()]);
            let _ = write!(path, "M{:.3} {:.3}L{:.3} {:.3}", a.x, a.y, b.x, b.y);
        }
    }

    println!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-19 -19 38 38\" width=\"800\" height=\"800\">\n\
         <rect x=\"-19\" y=\"-19\" width=\"38\" height=\"38\" fill=\"#E9EDF2\"/>\n\
         <path fill=\"none\" stroke=\"#1F2A44\" stroke-width=\"0.12\" stroke-linecap=\"round\" d=\"{path}\"/>\n</svg>"
    );
}
