//! Irregular grids given as polygon meshes, where faces are cells.

use crate::prelude_alloc::*;
mod penrose;
mod townscaper;

use super::{CellId, MAX_SLOTS, Point2, Topology};
use crate::collections::HashMap;

/// A grid of arbitrary polygons: each face of a mesh is a cell, and two cells are
/// neighbours when they share an edge.
///
/// Faces list vertex indices clockwise in y-down layout space; slot `i` is the edge from
/// vertex `i` to vertex `i + 1`, so slots follow polygon sides as on every planar grid.
/// Edges on the border have no neighbour.
#[derive(Debug, Clone, PartialEq)]
pub struct MeshTopology {
    /// Vertex positions in layout space.
    vertices: Vec<Point2>,
    /// Faces as clockwise lists of indices into `vertices`.
    faces: Vec<Vec<usize>>,
    /// For each face and slot, the face across that edge.
    adjacency: Vec<Vec<Option<CellId>>>,
}

impl MeshTopology {
    /// Builds a topology from `vertices` and clockwise `faces` of vertex indices.
    ///
    /// # Panics
    ///
    /// Panics when a face has fewer than three or more than [`MAX_SLOTS`] vertices, repeats a
    /// vertex, names a vertex that does not exist, or two faces run along the same edge in
    /// the same direction (a non-manifold mesh or inconsistent winding).
    #[must_use]
    pub fn new(vertices: Vec<Point2>, faces: Vec<Vec<usize>>) -> Self {
        let mut edges = HashMap::new();
        for (face, polygon) in faces.iter().enumerate() {
            assert!(
                (3..=MAX_SLOTS).contains(&polygon.len()),
                "face {face} must have 3 to {MAX_SLOTS} vertices"
            );
            let mut sorted = polygon.clone();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(sorted.len(), polygon.len(), "face {face} repeats a vertex");
            for (from, to) in polygon_edges(polygon) {
                assert!(
                    from < vertices.len() && to < vertices.len(),
                    "face {face} names a missing vertex"
                );
                let previous = edges.insert((from, to), face);
                assert!(
                    previous.is_none(),
                    "edge {from}-{to} is used twice in the same direction"
                );
            }
        }

        let adjacency = faces
            .iter()
            .map(|polygon| {
                polygon_edges(polygon)
                    .map(|(from, to)| edges.get(&(to, from)).copied())
                    .collect()
            })
            .collect();

        Self {
            vertices,
            faces,
            adjacency,
        }
    }

    /// Returns the vertex positions.
    #[must_use]
    pub fn vertices(&self) -> &[Point2] {
        &self.vertices
    }

    /// Returns the faces as clockwise lists of vertex indices.
    #[must_use]
    pub fn faces(&self) -> &[Vec<usize>] {
        &self.faces
    }
}

/// Returns the directed edges `(vertex i, vertex i + 1)` of a closed polygon.
fn polygon_edges(polygon: &[usize]) -> impl Iterator<Item = (usize, usize)> + '_ {
    polygon
        .iter()
        .zip(polygon.iter().cycle().skip(1))
        .map(|(&from, &to)| (from, to))
}

impl Topology for MeshTopology {
    fn cell_count(&self) -> usize {
        self.faces.len()
    }

    fn slot_count(&self, cell: CellId) -> usize {
        self.faces[cell].len()
    }

    fn neighbour(&self, cell: CellId, slot: usize) -> Option<CellId> {
        *self.adjacency[cell].get(slot)?
    }

    fn cell_polygon(&self, cell: CellId) -> Vec<Point2> {
        self.faces[cell].iter().map(|&v| self.vertices[v]).collect()
    }
}
