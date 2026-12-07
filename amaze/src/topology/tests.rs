//! Invariant tests shared by all topologies.

use super::*;
use crate::grid_coord_2d::GridCoord2D;
use crate::wall4_grid::Wall4Grid;
use crate::wall6_grid::Wall6Grid;

/// Slot of the eastern hex neighbour.
const HEX_EAST: usize = 0;

/// Slot of the south-eastern hex neighbour, which from column 0 lands on column 0 of the
/// next row.
const HEX_SOUTH_EAST: usize = 1;

/// Distance below which two layout points count as equal.
const EPSILON: f32 = 1e-4;

/// Returns whether two points are equal within [`EPSILON`].
fn close(a: Point2, b: Point2) -> bool {
    (a.x - b.x).abs() < EPSILON && (a.y - b.y).abs() < EPSILON
}

/// Checks that every slot has a symmetric opposite and that neighbours share the side.
fn assert_symmetric_with_shared_sides<T: Topology>(topology: &T) {
    for cell in topology.cells() {
        for slot in 0..topology.slot_count(cell) {
            let Some(other) = topology.neighbour(cell, slot) else {
                continue;
            };
            let back = topology.opposite_slot(cell, slot).expect("opposite exists");
            assert_eq!(topology.neighbour(other, back), Some(cell));

            match (topology.side(cell, slot), topology.side(other, back)) {
                (Some((a0, a1)), Some((b0, b1))) => {
                    assert!(
                        close(a0, b1) && close(a1, b0),
                        "cells {cell} and {other} share side"
                    );
                }
                (None, None) => {}
                _ => panic!("slot {slot} of cell {cell} has a side on one end only"),
            }
        }
    }
}

/// Opens a spanning tree: a horizontal path through every row, joined along column 0.
fn comb<T: Topology>(topology: T, width: usize, east: usize, south: usize) -> PassageGrid<T> {
    let mut grid = PassageGrid::new(topology);
    for cell in grid.topology().cells() {
        if cell % width + 1 < width {
            grid.set_slot(cell, east, true);
        }

        if cell % width == 0 {
            grid.set_slot(cell, south, true);
        }
    }

    grid
}

#[test]
fn square_topology_is_symmetric_and_planar() {
    assert_symmetric_with_shared_sides(&SquareTopology::new(5, 4));
}

#[test]
fn hex_topology_is_symmetric_and_planar() {
    assert_symmetric_with_shared_sides(&HexTopology::new(5, 4));
}

#[test]
fn square_slots_match_directions() {
    let topology = SquareTopology::new(3, 3);
    let centre = topology.cell_at(GridCoord2D::new(1, 1)).unwrap();
    let north = topology.neighbour(centre, SquareTopology::NORTH).unwrap();

    assert_eq!(topology.coord(north), GridCoord2D::new(1, 0));
    assert_eq!(topology.neighbours(0).count(), 2);
}

#[test]
fn hex_slots_match_directions() {
    let topology = HexTopology::new(4, 3);

    for cell in topology.cells() {
        let coord = topology.coord(cell);
        for slot in 0..6 {
            let expected = coord.try_neighbor(HexTopology::direction(slot), 4, 3);
            let actual = topology.neighbour(cell, slot).map(|n| topology.coord(n));
            assert_eq!(actual, expected, "cell {cell} slot {slot}");
        }
    }
}

#[test]
fn hex_slot_constants_match_directions() {
    use crate::direction6::Direction6;

    assert_eq!(HexTopology::slot(Direction6::EAST), Some(HEX_EAST));
    assert_eq!(HexTopology::slot(Direction6::SE), Some(HEX_SOUTH_EAST));
}

#[test]
fn comb_is_perfect() {
    let square = comb(
        SquareTopology::new(4, 3),
        4,
        SquareTopology::EAST,
        SquareTopology::SOUTH,
    );
    let hex = comb(HexTopology::new(4, 3), 4, HEX_EAST, HEX_SOUTH_EAST);

    assert!(square.is_perfect());
    assert!(hex.is_perfect());
}

#[test]
fn loop_is_not_perfect() {
    let mut grid = PassageGrid::new(SquareTopology::new(2, 2));
    grid.open_passage(0, 1);
    grid.open_passage(1, 3);
    grid.open_passage(3, 2);
    grid.open_passage(2, 0);

    assert!(grid.is_connected());
    assert!(!grid.is_perfect());

    grid.close_passage(2, 0);
    assert!(grid.is_perfect());
}

#[test]
fn distances_follow_open_passages() {
    let grid = comb(
        SquareTopology::new(3, 2),
        3,
        SquareTopology::EAST,
        SquareTopology::SOUTH,
    );

    assert_eq!(
        grid.distances(0),
        vec![Some(0), Some(1), Some(2), Some(1), Some(2), Some(3)]
    );
}

#[test]
fn wall4_round_trip() {
    let grid = comb(
        SquareTopology::new(4, 3),
        4,
        SquareTopology::EAST,
        SquareTopology::SOUTH,
    );
    let walls = Wall4Grid::from(&grid);

    assert_eq!(PassageGrid::from(&walls), grid);
    assert_eq!(walls.stats().dead_ends, 3);
}

#[test]
fn wall6_round_trip() {
    let grid = comb(HexTopology::new(4, 3), 4, HEX_EAST, HEX_SOUTH_EAST);
    let walls = Wall6Grid::from(&grid);

    assert_eq!(PassageGrid::from(&walls), grid);
}

#[test]
#[should_panic(expected = "not adjacent")]
fn opening_non_adjacent_cells_panics() {
    PassageGrid::new(SquareTopology::new(3, 3)).open_passage(0, 8);
}

#[test]
fn square8_topology_is_symmetric() {
    assert_symmetric_with_shared_sides(&Square8Topology::new(5, 4));
}

#[test]
fn square8_crossings_pair_up() {
    let topology = Square8Topology::new(4, 4);

    for cell in topology.cells() {
        for slot in 0..8 {
            let in_grid_diagonal =
                Square8Topology::is_diagonal(slot) && topology.neighbour(cell, slot).is_some();
            let Some((other, other_slot)) = topology.crossing(cell, slot) else {
                assert!(
                    !in_grid_diagonal,
                    "in-grid diagonal {slot} of {cell} has no crossing"
                );
                continue;
            };
            assert_eq!(topology.crossing(other, other_slot), Some((cell, slot)));
        }
    }
}

#[test]
fn crossing_diagonal_cannot_be_opened() {
    let mut grid = PassageGrid::new(Square8Topology::new(2, 2));
    grid.set_slot(2, Square8Topology::NORTH_EAST, true);

    assert!(!grid.can_open(3, Square8Topology::NORTH_WEST));
    assert!(!grid.can_open_between(0, 3));
    assert!(grid.can_open_between(0, 1));
}

#[test]
fn octagon_square_topology_is_symmetric_and_planar() {
    assert_symmetric_with_shared_sides(&OctagonSquareTopology::new(4, 3));
}

#[test]
fn octagon_square_counts_and_degrees() {
    let topology = OctagonSquareTopology::new(4, 3);

    assert_eq!(topology.cell_count(), 12 + 6);
    assert!(topology.is_octagon(5));
    assert_eq!(topology.neighbours(5).count(), 8);
    assert_eq!(topology.neighbours(12).count(), 4);
}

#[test]
fn triangle_topology_is_symmetric_and_planar() {
    assert_symmetric_with_shared_sides(&TriangleTopology::new(7, 4));
}

#[test]
fn triangle_orientation_alternates() {
    let topology = TriangleTopology::new(4, 2);

    assert!(topology.points_up(0));
    assert!(!topology.points_up(1));
    assert!(!topology.points_up(4));
    assert_eq!(topology.neighbours(6).count(), 3);
}

#[test]
fn single_triangle_column_is_disconnected() {
    let grid = PassageGrid::new(TriangleTopology::new(1, 3));

    assert_eq!(grid.topology().neighbours(1).count(), 1);
    assert_eq!(grid.topology().neighbours(2).count(), 0);
}

#[test]
fn polar_topology_is_symmetric_and_planar() {
    assert_symmetric_with_shared_sides(&PolarTopology::new(7));
}

#[test]
fn polar_rings_subdivide() {
    let topology = PolarTopology::new(5);

    let lens: Vec<usize> = (0..5).map(|ring| topology.ring_len(ring)).collect();
    assert_eq!(lens, [1, 6, 12, 24, 24]);
    assert_eq!(topology.cell_count(), 67);
    assert_eq!(topology.neighbours(0).count(), 6);
    assert_eq!(topology.position(7), (2, 0));
}

#[test]
fn polar_single_cell_has_no_neighbours() {
    let topology = PolarTopology::new(1);

    assert_eq!(topology.cell_count(), 1);
    assert_eq!(topology.neighbours(0).count(), 0);
}

#[test]
fn cairo_topology_is_symmetric_and_planar() {
    assert_symmetric_with_shared_sides(&CairoTopology::new(5, 4));
}

#[test]
fn cairo_pentagons_are_equilateral_with_five_neighbours() {
    let topology = CairoTopology::new(6, 6);
    let first = topology.side(0, 0).expect("side");
    let length = (first.1.x - first.0.x).hypot(first.1.y - first.0.y);

    for cell in topology.cells() {
        for slot in 0..5 {
            let (a, b) = topology.side(cell, slot).expect("side");
            assert!(((b.x - a.x).hypot(b.y - a.y) - length).abs() < EPSILON);
        }
    }

    let interior = topology
        .cells()
        .filter(|&c| topology.neighbours(c).count() == 5);
    assert!(interior.count() > 0);
    assert_eq!(topology.cell_count(), 5 * 6 + 6 * 5);
}

#[test]
fn cairo_lattices_of_two_or_more_squares_are_connected() {
    for (width, height) in [(2, 2), (2, 7), (7, 2), (5, 5)] {
        let mut grid = PassageGrid::new(CairoTopology::new(width, height));
        for cell in grid.topology().cells() {
            for slot in 0..5 {
                if grid.topology().neighbour(cell, slot).is_some() {
                    grid.set_slot(cell, slot, true);
                }
            }
        }

        assert!(grid.is_connected(), "{width}x{height}");
    }
}
