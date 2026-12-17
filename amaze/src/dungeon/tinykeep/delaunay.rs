//! Delaunay triangulation by Bowyer-Watson, for picking loop corridors.

use crate::collections::HashMap;
use crate::prelude_alloc::*;

/// Returns the edges `(a, b)`, `a < b`, of the Delaunay triangulation of `points`, sorted.
///
/// Bowyer-Watson inserts the points one by one into a triangulation that starts as one huge
/// triangle around them, replacing every triangle whose circumcircle holds the new point.
/// Quadratic, which is fine for the few dozen rooms of a dungeon. Degenerate inputs (all
/// points on a line) may miss edges; callers must not rely on the result being connected.
#[must_use]
pub fn delaunay_edges(points: &[(f64, f64)]) -> Vec<(usize, usize)> {
    let n = points.len();
    if n < 2 {
        return Vec::new();
    }

    let mut vertices = points.to_vec();
    vertices.extend(super_triangle(points));
    let mut triangles: Vec<[usize; 3]> = vec![[n, n + 1, n + 2]];

    for point in 0..n {
        let bad: Vec<usize> = (0..triangles.len())
            .filter(|&t| in_circumcircle(&vertices, triangles[t], vertices[point]))
            .collect();
        let boundary = cavity_boundary(&triangles, &bad);
        for &t in bad.iter().rev() {
            triangles.swap_remove(t);
        }

        triangles.extend(boundary.into_iter().map(|(a, b)| [a, b, point]));
    }

    let mut edges: Vec<(usize, usize)> = triangles
        .iter()
        .filter(|t| t.iter().all(|&v| v < n))
        .flat_map(|&[a, b, c]| [(a, b), (b, c), (c, a)])
        .map(|(a, b)| (a.min(b), a.max(b)))
        .collect();
    edges.sort_unstable();
    edges.dedup();

    edges
}

/// Returns three points of a triangle far around all `points`.
fn super_triangle(points: &[(f64, f64)]) -> [(f64, f64); 3] {
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for &(x, y) in points {
        (min_x, min_y, max_x, max_y) = (min_x.min(x), min_y.min(y), max_x.max(x), max_y.max(y));
    }

    let span = (max_x - min_x).max(max_y - min_y).max(1.0) * 20.0;
    let (cx, cy) = (f64::midpoint(min_x, max_x), f64::midpoint(min_y, max_y));

    [
        (cx - span, cy - span),
        (cx + span, cy - span),
        (cx, cy + span),
    ]
}

/// Returns whether `point` lies strictly inside the circumcircle of `triangle`.
fn in_circumcircle(vertices: &[(f64, f64)], triangle: [usize; 3], point: (f64, f64)) -> bool {
    let [a, b, c] = triangle.map(|v| (vertices[v].0 - point.0, vertices[v].1 - point.1));
    let lift = |p: (f64, f64)| p.0.mul_add(p.0, p.1 * p.1);
    let determinant = lift(a).mul_add(
        b.0.mul_add(c.1, -(c.0 * b.1)),
        lift(b).mul_add(
            c.0.mul_add(a.1, -(a.0 * c.1)),
            lift(c) * a.0.mul_add(b.1, -(b.0 * a.1)),
        ),
    );
    let (pa, pb, pc) = (
        vertices[triangle[0]],
        vertices[triangle[1]],
        vertices[triangle[2]],
    );
    let orientation = (pb.0 - pa.0).mul_add(pc.1 - pa.1, -((pb.1 - pa.1) * (pc.0 - pa.0)));

    determinant * orientation.signum() > 0.0
}

/// Returns the edges of the bad triangles that only one of them has: the boundary of the
/// cavity the new point fills.
fn cavity_boundary(triangles: &[[usize; 3]], bad: &[usize]) -> Vec<(usize, usize)> {
    let edges: Vec<(usize, usize)> = bad
        .iter()
        .flat_map(|&t| {
            let [a, b, c] = triangles[t];
            [(a, b), (b, c), (c, a)]
        })
        .collect();

    let mut counts: HashMap<(usize, usize), usize> = HashMap::with_capacity(edges.len());
    for &(a, b) in &edges {
        *counts.entry((a.min(b), a.max(b))).or_default() += 1;
    }

    edges
        .into_iter()
        .filter(|&(a, b)| counts[&(a.min(b), a.max(b))] == 1)
        .collect()
}
