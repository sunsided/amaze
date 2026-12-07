//! Writes a maze on the heptagonal tiling of the hyperbolic plane as an SVG.
//!
//! Run with `cargo run -p amaze --example hyperbolic --release > hyperbolic.svg`.

use amaze::generators::{MazeGenerator, Wilson};
use amaze::topology::{HyperbolicTopology, Topology};
use std::fmt::Write as _;

/// Carves a Wilson maze on five rings of `{7, 3}` and prints its walls in the Poincaré disk.
fn main() {
    let maze = Wilson::new(7).generate(HyperbolicTopology::new(7, 3, 5));
    let tiling = maze.topology();
    let mut svg = String::from(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-10.5 -10.5 21 21\" width=\"800\" height=\"800\">\n\
         <circle r=\"10\" fill=\"#E9EDF2\" stroke=\"#1F2A44\" stroke-width=\"0.04\"/>\n<path fill=\"none\" stroke=\"#1F2A44\" stroke-width=\"0.03\" stroke-linecap=\"round\" d=\"",
    );
    for cell in tiling.cells() {
        let corners = tiling.cell_polygon(cell);
        for slot in 0..tiling.slot_count(cell) {
            let open = tiling
                .neighbour(cell, slot)
                .is_some_and(|n| maze.open_neighbours(cell).any(|o| o == n));
            // Draw each shared wall once, from the cell with the smaller id.
            if open || tiling.neighbour(cell, slot).is_some_and(|n| n < cell) {
                continue;
            }

            let (a, b) = (corners[slot], corners[(slot + 1) % corners.len()]);
            let _ = write!(svg, "M{:.4} {:.4}L{:.4} {:.4}", a.x, a.y, b.x, b.y);
        }
    }

    svg.push_str("\"/>\n</svg>\n");
    print!("{svg}");
}
