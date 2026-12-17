//! Penrose rhombus tilings (P3) built by deflating Robinson triangles.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use super::MeshTopology;
use crate::collections::HashMap;
use crate::topology::Point2;
use core::f64::consts::PI;

/// The golden ratio.
const PHI: f64 = 1.618_033_988_749_895;

/// A Robinson triangle: half of a thin or thick rhombus, cut along `b`–`c`.
#[derive(Debug, Clone, Copy)]
struct Triangle {
    /// Whether this is half a thick rhombus (36° apex at `a`) rather than a thin one.
    thick: bool,
    /// The apex, the rhombus corner opposite the cut.
    a: (f64, f64),
    /// One end of the cut.
    b: (f64, f64),
    /// The other end of the cut.
    c: (f64, f64),
}

impl MeshTopology {
    /// Builds a patch of the Penrose rhombus tiling (P3): thick and thin rhombi that tile
    /// the plane without ever repeating, after `subdivisions` deflations of a wheel of ten
    /// triangles, inside a decagon. Each deflation multiplies the cells by about `φ² ≈ 2.6`:
    /// 160 after 4, 1,140 after 6, 7,920 after 8; 0 gives none. Edges are one layout unit
    /// long.
    ///
    /// Each deflation splits every Robinson triangle into two or three smaller ones by
    /// the golden ratio; halves that meet across their cut join into rhombi, and the halves
    /// on the rim, which have no partner, are dropped. Every cell has four neighbours
    /// except on the rim, and the mesh has no translational symmetry, so no two parts of
    /// a maze on it look alike.
    ///
    /// # Panics
    ///
    /// Panics when `subdivisions` exceeds 12, which already gives about 370,000 cells.
    ///
    /// # Examples
    ///
    /// ```
    /// use amaze::topology::{MeshTopology, Topology};
    ///
    /// let tiling = MeshTopology::penrose(4);
    /// assert!(tiling.cells().all(|c| tiling.slot_count(c) == 4));
    /// assert_eq!(tiling.cell_count(), 160);
    /// ```
    #[must_use]
    pub fn penrose(subdivisions: usize) -> Self {
        assert!(subdivisions <= 12, "at most 12 subdivisions");

        let mut triangles = wheel();
        for _ in 0..subdivisions {
            triangles = triangles.iter().flat_map(deflate).collect();
        }

        let scale = PHI.powi(i32::try_from(subdivisions).unwrap_or(12));
        rhombi(&triangles, scale)
    }
}

/// Returns the ten triangles around the origin that make up the first decagon.
fn wheel() -> Vec<Triangle> {
    (0..10)
        .map(|i| {
            let angle = |k: f64| (2.0 * f64::from(i) + k) * PI / 10.0;
            let (mut b, mut c) = (
                (angle(-1.0).cos(), angle(-1.0).sin()),
                (angle(1.0).cos(), angle(1.0).sin()),
            );
            if i % 2 == 0 {
                // Mirror every other triangle, so neighbours across a spoke match up.
                core::mem::swap(&mut b, &mut c);
            }

            Triangle {
                thick: false,
                a: (0.0, 0.0),
                b,
                c,
            }
        })
        .collect()
}

/// Splits a triangle into its two or three successors.
fn deflate(t: &Triangle) -> Vec<Triangle> {
    let towards = |from: (f64, f64), to: (f64, f64)| {
        (
            from.0 + (to.0 - from.0) / PHI,
            from.1 + (to.1 - from.1) / PHI,
        )
    };
    if t.thick {
        let q = towards(t.b, t.a);
        let r = towards(t.b, t.c);
        vec![
            Triangle {
                thick: true,
                a: r,
                b: t.c,
                c: t.a,
            },
            Triangle {
                thick: true,
                a: q,
                b: r,
                c: t.b,
            },
            Triangle {
                thick: false,
                a: r,
                b: q,
                c: t.a,
            },
        ]
    } else {
        let p = towards(t.a, t.b);
        vec![
            Triangle {
                thick: false,
                a: t.c,
                b: p,
                c: t.b,
            },
            Triangle {
                thick: true,
                a: p,
                b: t.c,
                c: t.a,
            },
        ]
    }
}

/// Joins triangles that share their cut into rhombi, drops the unpaired ones on the rim,
/// and builds the mesh with points scaled by `scale`.
fn rhombi(triangles: &[Triangle], scale: f64) -> MeshTopology {
    let mut points = Points::default();
    let ids: Vec<[usize; 3]> = triangles
        .iter()
        .map(|t| [t.a, t.b, t.c].map(|p| points.id(p, scale)))
        .collect();

    let mut halves: HashMap<(bool, usize, usize), usize> = HashMap::new();
    let mut faces = Vec::new();
    for (index, (t, &[a, b, c])) in triangles.iter().zip(&ids).enumerate() {
        match halves.remove(&(t.thick, b.min(c), b.max(c))) {
            Some(other) => {
                let partner = ids[other][0];
                faces.push(points.clockwise(vec![a, b, partner, c]));
            }
            None => {
                halves.insert((t.thick, b.min(c), b.max(c)), index);
            }
        }
    }

    // Keep only the vertices that faces use, renumbered in order of first use.
    let mut renumber = vec![usize::MAX; points.positions.len()];
    let mut vertices = Vec::new();
    for face in &mut faces {
        for v in face.iter_mut() {
            if renumber[*v] == usize::MAX {
                renumber[*v] = vertices.len();
                vertices.push(points.positions[*v]);
            }

            *v = renumber[*v];
        }
    }

    MeshTopology::new(vertices, faces)
}

/// Distinct points, found again by their rounded coordinates.
#[derive(Debug, Default)]
struct Points {
    /// Positions in layout space.
    positions: Vec<Point2>,
    /// Index of each rounded position.
    index: HashMap<(i64, i64), usize>,
}

impl Points {
    /// Returns the id of the point `p` scaled by `scale`, adding it when new.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "layout is in f32 and keys are rounded"
    )]
    fn id(&mut self, p: (f64, f64), scale: f64) -> usize {
        let (x, y) = (p.0 * scale, p.1 * scale);
        let key = ((x * 1e5).round() as i64, (y * 1e5).round() as i64);
        let next = self.positions.len();
        let id = *self.index.entry(key).or_insert(next);
        if id == next {
            self.positions.push(Point2::new(x as f32, y as f32));
        }

        id
    }

    /// Returns the face reversed when needed so it runs clockwise in y-down layout space,
    /// where the shoelace sum is positive.
    fn clockwise(&self, mut face: Vec<usize>) -> Vec<usize> {
        let area: f32 = (0..face.len())
            .map(|i| {
                let (p, q) = (
                    self.positions[face[i]],
                    self.positions[face[(i + 1) % face.len()]],
                );
                p.x * q.y - q.x * p.y
            })
            .sum();
        if area < 0.0 {
            face.reverse();
        }

        face
    }
}
