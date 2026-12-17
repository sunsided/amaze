//! Organic quad grids in the style of Oskar Stålberg's Townscaper.

use super::{MeshTopology, polygon_edges};
use crate::collections::{BTreeSet, HashMap};
use crate::prelude_alloc::*;
use crate::topology::Point2;
use rand::SeedableRng;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;

/// Height of an equilateral triangle with unit edges: `√3 / 2`.
const TRIANGLE_HEIGHT: f32 = 0.866_025_4;

/// Number of relaxation passes over the inner vertices.
const RELAX_PASSES: usize = 12;

/// How far each relaxation pass moves a vertex towards the average of its neighbours.
const RELAX_STEP: f32 = 0.5;

impl MeshTopology {
    /// Builds an irregular grid of quads, every cell with four sides, inside a hexagon of
    /// `radius` triangle edges.
    ///
    /// A triangle lattice fills the hexagon; random pairs of neighbouring triangles merge
    /// into quads; every face is split into quads around its centre; finally inner vertices
    /// move towards the average of their neighbours. The same `radius` and `seed` always give
    /// the same grid. Layout unit: one triangle edge before subdivision.
    ///
    /// See <https://boristhebrave.com/docs/sylves/1/articles/tutorials/townscaper.html>.
    #[must_use]
    pub fn townscaper(radius: usize, seed: u64) -> Self {
        let (mut vertices, triangles) = hexagon_of_triangles(radius);
        let faces = merge_pairs(triangles, &mut StdRng::seed_from_u64(seed));
        let faces = subdivide(&mut vertices, &faces);
        relax(&mut vertices, &faces);

        Self::new(vertices, faces)
    }
}

/// Returns the vertices and clockwise triangles of a triangle lattice filling a hexagon of
/// `radius` edges.
fn hexagon_of_triangles(radius: usize) -> (Vec<Point2>, Vec<Vec<usize>>) {
    let side = 2 * radius;
    let inside =
        |q: usize, r: usize| q <= side && r <= side && (radius..=3 * radius).contains(&(q + r));

    let mut index = HashMap::new();
    let mut vertices = Vec::new();
    for r in 0..=side {
        for q in (0..=side).filter(|&q| inside(q, r)) {
            index.insert((q, r), vertices.len());
            let (q, r) = (lattice(q), lattice(r));
            vertices.push(Point2::new(
                q + 0.5 * r - 0.5 * lattice(radius),
                r * TRIANGLE_HEIGHT,
            ));
        }
    }

    let mut triangles = Vec::new();
    for r in 0..side {
        for q in 0..side {
            let corners = [
                [(q, r), (q + 1, r), (q, r + 1)],
                [(q + 1, r), (q + 1, r + 1), (q, r + 1)],
            ];
            for corners in corners {
                let ids: Option<Vec<usize>> =
                    corners.iter().map(|c| index.get(c).copied()).collect();
                triangles.extend(ids);
            }
        }
    }

    (vertices, triangles)
}

/// Converts a lattice index to a layout coordinate.
fn lattice(index: usize) -> f32 {
    crate::topology::square::index_as_f32(index)
}

/// Merges random pairs of triangles that share an edge into quads; unpaired triangles stay.
fn merge_pairs(triangles: Vec<Vec<usize>>, rng: &mut StdRng) -> Vec<Vec<usize>> {
    let mut owner = HashMap::new();
    for (face, triangle) in triangles.iter().enumerate() {
        for edge in polygon_edges(triangle) {
            owner.insert(edge, face);
        }
    }

    let mut shared: Vec<(usize, usize)> = owner
        .keys()
        .copied()
        .filter(|&(from, to)| from < to && owner.contains_key(&(to, from)))
        .collect();
    shared.sort_unstable();
    shared.shuffle(rng);

    let mut merged = vec![false; triangles.len()];
    let mut faces = Vec::new();
    for (from, to) in shared {
        let (a, b) = (owner[&(from, to)], owner[&(to, from)]);
        if merged[a] || merged[b] {
            continue;
        }

        merged[a] = true;
        merged[b] = true;
        faces.push(vec![
            to,
            apex(&triangles[a], from, to),
            from,
            apex(&triangles[b], to, from),
        ]);
    }

    faces.extend(
        triangles
            .into_iter()
            .zip(merged)
            .filter(|(_, m)| !m)
            .map(|(t, _)| t),
    );
    faces
}

/// Returns the vertex of `triangle` that is not on its edge `from`-`to`.
fn apex(triangle: &[usize], from: usize, to: usize) -> usize {
    *triangle
        .iter()
        .find(|&&v| v != from && v != to)
        .expect("a triangle has a third vertex")
}

/// Splits every face into quads around its centroid, sharing edge midpoints between faces.
fn subdivide(vertices: &mut Vec<Point2>, faces: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let mut midpoints = HashMap::new();
    let mut quads = Vec::new();

    for face in faces {
        let centre = centroid(face.iter().map(|&v| vertices[v]));
        let centre_id = vertices.len();
        vertices.push(centre);

        let mids: Vec<usize> = polygon_edges(face)
            .map(|(from, to)| {
                *midpoints
                    .entry((from.min(to), from.max(to)))
                    .or_insert_with(|| {
                        vertices.push(centroid([vertices[from], vertices[to]].into_iter()));
                        vertices.len() - 1
                    })
            })
            .collect();

        for (i, &corner) in face.iter().enumerate() {
            let before = mids[(i + mids.len() - 1) % mids.len()];
            quads.push(vec![corner, mids[i], centre_id, before]);
        }
    }

    quads
}

/// Returns the average of `points`, which must not be empty.
fn centroid(points: impl Iterator<Item = Point2>) -> Point2 {
    let (sum, count) = points.fold((Point2::default(), 0_usize), |(sum, count), p| {
        (Point2::new(sum.x + p.x, sum.y + p.y), count + 1)
    });
    debug_assert!(count > 0, "centroid of no points");
    let count = lattice(count);

    Point2::new(sum.x / count, sum.y / count)
}

/// Moves every vertex not on the border towards the average of its neighbours, a few times.
fn relax(vertices: &mut [Point2], faces: &[Vec<usize>]) {
    // Ordered, so neighbour averages sum in the same order on every run.
    let directed: BTreeSet<(usize, usize)> =
        faces.iter().flat_map(|face| polygon_edges(face)).collect();

    let mut neighbours = vec![Vec::new(); vertices.len()];
    let mut border = vec![false; vertices.len()];
    for &(from, to) in &directed {
        neighbours[from].push(to);
        if !directed.contains(&(to, from)) {
            border[from] = true;
            border[to] = true;
            neighbours[to].push(from);
        }
    }

    for _ in 0..RELAX_PASSES {
        let previous = vertices.to_vec();
        for (vertex, around) in neighbours.iter().enumerate() {
            if border[vertex] || around.is_empty() {
                continue;
            }

            let target = centroid(around.iter().map(|&n| previous[n]));
            let p = previous[vertex];
            vertices[vertex] = Point2::new(
                RELAX_STEP.mul_add(target.x - p.x, p.x),
                RELAX_STEP.mul_add(target.y - p.y, p.y),
            );
        }
    }
}
