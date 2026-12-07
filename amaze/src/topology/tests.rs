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
pub(super) fn assert_symmetric_with_shared_sides<T: Topology>(topology: &T) {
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

/// Checks that every neighbour link has a symmetric opposite, ignoring geometry.
fn assert_symmetric<T: Topology>(topology: &T) {
    for cell in topology.cells() {
        for slot in 0..topology.slot_count(cell) {
            let Some(other) = topology.neighbour(cell, slot) else {
                continue;
            };
            let back = topology.opposite_slot(cell, slot).expect("opposite exists");
            assert_eq!(
                topology.neighbour(other, back),
                Some(cell),
                "{cell} slot {slot}"
            );
        }
    }
}

#[test]
fn wrapped_topologies_are_symmetric() {
    for (width, height) in [(1, 1), (1, 4), (2, 3), (5, 4)] {
        assert_symmetric(&WrappedSquareTopology::torus(width, height));
        assert_symmetric(&WrappedSquareTopology::mobius(width, height));
        assert_symmetric(&WrappedSquareTopology::klein(width, height));
        let projective = WrappedSquareTopology::new(width, height, Wrap::Twisted, Wrap::Twisted);
        assert_symmetric(&projective);
    }
}

#[test]
fn torus_cells_have_four_neighbours() {
    let torus = WrappedSquareTopology::torus(4, 3);

    assert!(
        torus
            .cells()
            .all(|cell| torus.neighbours(cell).count() == 4)
    );
    assert_eq!(torus.neighbour(3, SquareTopology::EAST), Some(0));
    assert_eq!(torus.neighbour(0, SquareTopology::NORTH), Some(8));
}

#[test]
fn mobius_twists_and_keeps_walls() {
    let strip = WrappedSquareTopology::mobius(4, 3);

    // Leaving (3, 0) to the east enters (0, 2).
    assert_eq!(strip.neighbour(3, SquareTopology::EAST), Some(8));
    assert_eq!(strip.neighbour(0, SquareTopology::NORTH), None);
}

#[test]
fn one_cell_axis_never_wraps_onto_itself() {
    let ring = WrappedSquareTopology::torus(1, 3);

    assert_eq!(ring.neighbour(0, SquareTopology::EAST), None);
    assert_eq!(ring.neighbours(0).count(), 2);
}

#[test]
fn portals_link_both_ends() {
    let portals = Portals::new(SquareTopology::new(4, 4), vec![(0, 15), (0, 5)]);

    assert_symmetric_with_shared_sides(&portals);
    assert_eq!(portals.slot_count(0), 6);
    assert_eq!(portals.neighbour(0, 4), Some(15));
    assert_eq!(portals.neighbour(0, 5), Some(5));
    assert_eq!(portals.opposite_slot(0, 5), Some(4));
    assert_eq!(portals.side(0, 4), None);
}

#[test]
#[should_panic(expected = "itself")]
fn portal_to_itself_panics() {
    let _ = Portals::new(SquareTopology::new(2, 2), vec![(1, 1)]);
}

#[test]
fn masked_keeps_only_marked_cells() {
    let mask = Masked::from_ascii("##.\n.##\n#");

    assert_eq!(mask.cell_count(), 5);
    assert_eq!(mask.inner().width(), 3);
    assert_eq!(mask.inner_cell(2), 4);
    assert_eq!(mask.cell_of(2), None);
    assert_eq!(mask.neighbours(0).collect::<Vec<_>>(), [1]);
    assert_symmetric_with_shared_sides(&mask);
}

#[test]
fn components_are_labelled_by_lowest_cell() {
    let mask = Masked::from_ascii("#.#\n#.#");
    let (labels, count) = component_labels(&mask);

    assert_eq!(count, 2);
    assert_eq!(labels, [0, 1, 0, 1]);
}

#[test]
fn masked_crossings_only_name_passages_inside_the_mask() {
    let full = Masked::new(Square8Topology::new(2, 2), |_| true);
    let cut = Masked::new(Square8Topology::new(2, 2), |cell| cell != 1);

    assert_eq!(
        full.crossing(0, Square8Topology::SOUTH_EAST),
        Some((1, Square8Topology::SOUTH_WEST))
    );
    assert_eq!(cut.crossing(0, Square8Topology::SOUTH_EAST), None);
}

#[test]
fn layered_grids_link_levels_symmetrically() {
    assert_symmetric_with_shared_sides(&Layered::new(SquareTopology::new(3, 2), 3));
    assert_symmetric_with_shared_sides(&Layered::new(HexTopology::new(3, 2), 2));
    assert_symmetric_with_shared_sides(&Layered::new(Square8Topology::new(3, 3), 2));
}

#[test]
fn layered_up_and_down_slots() {
    let cube = Layered::new(SquareTopology::new(3, 2), 3);

    assert_eq!(cube.cell_count(), 18);
    assert_eq!(cube.level(7), 1);
    assert_eq!(cube.base_cell(7), 1);
    assert_eq!(cube.up_slot(7), 4);
    assert_eq!(cube.neighbour(7, 4), Some(13));
    assert_eq!(cube.neighbour(7, 5), Some(1));
    assert_eq!(cube.neighbour(1, 5), None);
    assert_eq!(cube.neighbour(13, 4), None);
    assert_eq!(cube.side(7, 4), None);
    assert_eq!(cube.cell_at(1, 6), None);
    assert_eq!(cube.cell_at(3, 0), None);
}

#[test]
fn layered_crossings_stay_on_their_level() {
    let stack = Layered::new(Square8Topology::new(2, 2), 2);

    assert_eq!(
        stack.crossing(4, Square8Topology::SOUTH_EAST),
        Some((5, Square8Topology::SOUTH_WEST))
    );
}

#[test]
fn weave_topology_is_symmetric() {
    assert_symmetric_with_shared_sides(&WeaveTopology::new(5, 4));
}

#[test]
fn tunnels_need_a_crossing_corridor_and_block_it() {
    let mut grid = PassageGrid::new(WeaveTopology::new(3, 3));
    let east_tunnel = SquareTopology::EAST + WeaveTopology::TUNNEL;

    // Tunnel from (0, 1) under (1, 1) to (2, 1) needs (1, 1) open north and south.
    assert!(!grid.can_open(3, east_tunnel));
    grid.open_passage(1, 4);
    grid.open_passage(4, 7);
    assert!(grid.can_open(3, east_tunnel));

    grid.set_slot(3, east_tunnel, true);
    assert!(!grid.can_open_between(3, 4));
    assert!(!grid.can_open_between(4, 5));

    // The corridor over the tunnel must stay open; unrelated passages may close.
    assert!(!grid.can_close(4, SquareTopology::NORTH));
    assert!(!grid.can_close(7, SquareTopology::NORTH));
    assert!(grid.can_close(3, east_tunnel));
    assert!(
        !grid.can_close(0, SquareTopology::EAST),
        "closed passages cannot close"
    );
}

/// Returns twice the signed area of `polygon`, positive when clockwise in y-down space.
fn doubled_area(polygon: &[Point2]) -> f32 {
    polygon
        .iter()
        .zip(polygon.iter().cycle().skip(1))
        .map(|(a, b)| a.x * b.y - b.x * a.y)
        .sum()
}

#[test]
fn townscaper_grid_is_all_clockwise_quads() {
    let grid = MeshTopology::townscaper(4, 7);

    assert_symmetric_with_shared_sides(&grid);
    assert!(grid.cell_count() > 100);
    for cell in grid.cells() {
        assert_eq!(grid.slot_count(cell), 4);
        assert!(
            doubled_area(&grid.cell_polygon(cell)) > 0.0,
            "cell {cell} is not clockwise"
        );
    }
}

#[test]
fn townscaper_grid_depends_only_on_its_seed() {
    assert_eq!(
        MeshTopology::townscaper(3, 1),
        MeshTopology::townscaper(3, 1)
    );
    assert_ne!(
        MeshTopology::townscaper(3, 1),
        MeshTopology::townscaper(3, 2)
    );
}

#[test]
fn mesh_links_faces_through_shared_edges() {
    let square = |x: f32, y: f32| Point2::new(x, y);
    let vertices = vec![
        square(0.0, 0.0),
        square(1.0, 0.0),
        square(2.0, 0.0),
        square(0.0, 1.0),
        square(1.0, 1.0),
        square(2.0, 1.0),
    ];
    let mesh = MeshTopology::new(vertices, vec![vec![0, 1, 4, 3], vec![1, 2, 5, 4]]);

    assert_eq!(mesh.neighbour(0, 1), Some(1));
    assert_eq!(mesh.neighbour(1, 3), Some(0));
    assert_eq!(mesh.neighbour(0, 0), None);
    assert_symmetric_with_shared_sides(&mesh);
}

#[test]
#[should_panic(expected = "repeats a vertex")]
fn mesh_rejects_faces_with_repeated_vertices() {
    let vertices = vec![
        Point2::new(0.0, 0.0),
        Point2::new(1.0, 0.0),
        Point2::new(0.0, 1.0),
    ];
    let _ = MeshTopology::new(vertices, vec![vec![0, 1, 1, 2]]);
}

#[test]
fn uniform_polar_rings_keep_their_cell_count() {
    let topology = PolarTopology::uniform(5, 8);
    assert_symmetric_with_shared_sides(&topology);

    let lens: Vec<usize> = (0..5).map(|ring| topology.ring_len(ring)).collect();
    assert_eq!(lens, [1, 8, 8, 8, 8]);
    assert_eq!(topology.neighbours(topology.cell_at(2, 3)).count(), 4);
}
