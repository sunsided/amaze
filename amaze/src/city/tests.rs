//! Tests of city grids.

use super::{CityGrid, CityTile, RoadClass, RoadShape};
use crate::grid_coord_2d::GridCoord2D;

/// Returns a city with a road along the given tiles.
fn roads(width: usize, height: usize, tiles: &[(usize, usize)]) -> CityGrid {
    let mut city = CityGrid::new(width, height);
    for &(x, y) in tiles {
        city.set(GridCoord2D::new(x, y), CityTile::Road(RoadClass::Street));
    }

    city
}

#[test]
fn masks_and_shapes_follow_the_neighbours() {
    // A T: a horizontal road with a branch going down from its middle.
    let city = roads(
        5,
        4,
        &[(0, 1), (1, 1), (2, 1), (3, 1), (4, 1), (2, 2), (2, 3)],
    );

    assert_eq!(
        city.road_mask(GridCoord2D::new(2, 1)),
        Some(0b0110 | 0b1000)
    );
    assert_eq!(
        city.road_shape(GridCoord2D::new(2, 1)),
        Some(RoadShape::Tee)
    );
    assert_eq!(
        city.road_shape(GridCoord2D::new(1, 1)),
        Some(RoadShape::Straight)
    );
    assert_eq!(
        city.road_shape(GridCoord2D::new(2, 3)),
        Some(RoadShape::DeadEnd)
    );
    assert_eq!(city.road_shape(GridCoord2D::new(0, 0)), None);
    assert_eq!(RoadShape::from_mask(0b0011), RoadShape::Corner);
    assert_eq!(RoadShape::from_mask(0), RoadShape::Isolated);
}

#[test]
fn the_graph_joins_junctions_by_runs() {
    let city = roads(
        5,
        4,
        &[(0, 1), (1, 1), (2, 1), (3, 1), (4, 1), (2, 2), (2, 3)],
    );
    let graph = city.road_graph();

    assert_eq!(graph.nodes.len(), 4);
    assert_eq!(graph.edges.len(), 3);
    assert_eq!(
        graph
            .edges
            .iter()
            .map(super::RoadEdge::length)
            .sum::<usize>(),
        6
    );
}

#[test]
fn corners_belong_to_runs_and_rings_get_a_node() {
    let ring = roads(4, 4, &[(1, 1), (2, 1), (2, 2), (1, 2)]);
    let graph = ring.road_graph();

    assert_eq!(graph.nodes.len(), 1);
    assert_eq!(graph.edges.len(), 1);
    assert_eq!(graph.edges[0].from, graph.edges[0].to);
    assert_eq!(graph.edges[0].length(), 4);
}

#[test]
fn edge_class_is_the_narrowest_along_the_run() {
    let mut city = roads(5, 1, &[(0, 0), (1, 0), (2, 0), (3, 0), (4, 0)]);
    city.set(GridCoord2D::new(0, 0), CityTile::Road(RoadClass::Highway));
    city.set(GridCoord2D::new(3, 0), CityTile::Road(RoadClass::Alley));

    assert_eq!(city.road_graph().edges[0].class, RoadClass::Alley);
}

#[test]
fn moving_ai_export_marks_walkable_tiles() {
    let mut city = roads(3, 2, &[(0, 0)]);
    city.set(GridCoord2D::new(1, 0), CityTile::Water);
    city.set(
        GridCoord2D::new(2, 0),
        CityTile::Building { lot: 1, height: 3 },
    );
    city.set(GridCoord2D::new(0, 1), CityTile::Park);

    assert_eq!(
        city.to_moving_ai(),
        "type octile\nheight 2\nwidth 3\nmap\n.W@\n.@@\n"
    );
}
