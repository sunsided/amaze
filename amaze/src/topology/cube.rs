//! The surface of a cube: six square faces of `n × n` cells, unfolded into a cross.

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use super::{CellId, Point2, Topology};

/// A point or direction in the cube's frame, in half-cell units: x right, y down, z into
/// the screen. The cube spans `[0, 2n]` on each axis.
type Vector = [i64; 3];

/// One face of the cube: where it lies in space and where it sits in the unfolded net.
#[derive(Debug, Clone, Copy)]
struct Face {
    /// The corner where the face's local `(0, 0)` lies, in cell units.
    origin: Vector,
    /// Direction of growing local `x`, a unit axis.
    u: Vector,
    /// Direction of growing local `y`, a unit axis.
    v: Vector,
    /// Outward normal, a unit axis.
    normal: Vector,
    /// Column and row of the face in the cross-shaped net, in faces.
    net: (usize, usize),
}

/// The six faces, laid out as the net
///
/// ```text
///     U
///   L F R B
///     D
/// ```
///
/// with each face's local axes chosen so that faces next to each other in the net share
/// their common edge without a turn.
const FACES: [Face; 6] = [
    Face {
        origin: [0, 0, 1],
        u: [1, 0, 0],
        v: [0, 0, -1],
        normal: [0, -1, 0],
        net: (1, 0),
    },
    Face {
        origin: [0, 0, 1],
        u: [0, 0, -1],
        v: [0, 1, 0],
        normal: [-1, 0, 0],
        net: (0, 1),
    },
    Face {
        origin: [0, 0, 0],
        u: [1, 0, 0],
        v: [0, 1, 0],
        normal: [0, 0, -1],
        net: (1, 1),
    },
    Face {
        origin: [1, 0, 0],
        u: [0, 0, 1],
        v: [0, 1, 0],
        normal: [1, 0, 0],
        net: (2, 1),
    },
    Face {
        origin: [1, 0, 1],
        u: [-1, 0, 0],
        v: [0, 1, 0],
        normal: [0, 0, 1],
        net: (3, 1),
    },
    Face {
        origin: [0, 1, 0],
        u: [1, 0, 0],
        v: [0, 0, 1],
        normal: [0, 1, 0],
        net: (1, 2),
    },
];

/// The surface of a cube as a closed square grid with no boundary: every cell has four
/// neighbours, and passages fold over the cube's twelve edges (Jamis Buck, *Mazes for
/// Programmers*, ch. 14).
///
/// Cell `face * n² + y * n + x` is cell `(x, y)` of face `face`, in the order up, left,
/// front, right, back, down. Slots are north, east, south and west on the face, as on a
/// [`SquareTopology`](super::SquareTopology), and the polygons lay the faces out as a
/// cross-shaped net, so passages over a fold join cells that are apart in the drawing.
///
/// # Examples
///
/// ```
/// use amaze::generators::{MazeGenerator, Wilson};
/// use amaze::topology::{CubeTopology, Topology};
///
/// let cube = CubeTopology::new(4);
/// assert_eq!(cube.cell_count(), 96);
/// assert!(cube.cells().all(|c| cube.neighbours(c).count() == 4));
///
/// let maze = Wilson::new(1).generate(cube);
/// assert_eq!(maze.passage_count(), 95);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CubeTopology {
    /// Cells along each edge of a face; at least 1.
    size: usize,
    /// For every cell, its neighbours across slots north, east, south and west.
    neighbours: Vec<[CellId; 4]>,
}

impl CubeTopology {
    /// Creates a cube with faces of `size × size` cells.
    ///
    /// # Panics
    ///
    /// Panics when `size` is 0.
    #[must_use]
    pub fn new(size: usize) -> Self {
        assert!(size > 0, "a cube face needs at least one cell");
        let per_face = size * size;
        let neighbours = (0..6 * per_face)
            .map(|cell| {
                let (face, local) = (cell / per_face, cell % per_face);
                let (x, y) = (local % size, local / size);
                [0, 1, 2, 3].map(|slot| step(size, face, x, y, slot))
            })
            .collect();

        Self { size, neighbours }
    }

    /// Returns the number of cells along each edge of a face.
    #[must_use]
    pub const fn size(&self) -> usize {
        self.size
    }

    /// Returns the face of `cell`: 0 up, 1 left, 2 front, 3 right, 4 back, 5 down.
    #[must_use]
    pub const fn face(&self, cell: CellId) -> usize {
        cell / (self.size * self.size)
    }
}

impl Topology for CubeTopology {
    fn cell_count(&self) -> usize {
        self.neighbours.len()
    }

    fn slot_count(&self, _cell: CellId) -> usize {
        4
    }

    fn neighbour(&self, cell: CellId, slot: usize) -> Option<CellId> {
        self.neighbours.get(cell)?.get(slot).copied()
    }

    fn cell_polygon(&self, cell: CellId) -> Vec<Point2> {
        let n = self.size;
        let (face, local) = (cell / (n * n), cell % (n * n));
        let (col, row) = FACES[face].net;
        let x = to_f32(col * n + local % n);
        let y = to_f32(row * n + local / n);

        vec![
            Point2::new(x, y),
            Point2::new(x + 1.0, y),
            Point2::new(x + 1.0, y + 1.0),
            Point2::new(x, y + 1.0),
        ]
    }
}

/// Returns the cell next to `(x, y)` of `face` across `slot`, folding over the cube's
/// edge when the step leaves the face.
fn step(size: usize, face: usize, x: usize, y: usize, slot: usize) -> CellId {
    let here = FACES[face];
    let direction = match slot {
        0 => scale(here.v, -1),
        1 => here.u,
        2 => here.v,
        _ => scale(here.u, -1),
    };
    let n = to_i64(size);
    let centre = add(
        scale(here.origin, 2 * n),
        add(
            scale(here.u, 2 * to_i64(x) + 1),
            scale(here.v, 2 * to_i64(y) + 1),
        ),
    );
    let ahead = add(centre, scale(direction, 2));
    let (target, point) = match locate(size, face, ahead) {
        Some(_) => (face, ahead),
        // Off the edge: one half-step to the edge, then one down the adjacent face.
        None => {
            let folded = add(add(centre, direction), scale(here.normal, -1));
            let next = FACES
                .iter()
                .position(|f| f.normal == direction)
                .expect("every axis direction is some face's normal");
            (next, folded)
        }
    };
    let (tx, ty) = locate(size, target, point).expect("the folded centre lies on the face");

    target * size * size + ty * size + tx
}

/// Returns the local cell of `face` whose centre is `point` (half-cell units), or `None`
/// when the point lies off the face.
fn locate(size: usize, face: usize, point: Vector) -> Option<(usize, usize)> {
    let f = FACES[face];
    let relative = add(point, scale(f.origin, -2 * to_i64(size)));
    let (a, b) = (dot(relative, f.u), dot(relative, f.v));
    let inside = |t: i64| t > 0 && t < 2 * to_i64(size) && t % 2 == 1;
    let on_plane = dot(relative, f.normal) == 0;

    (on_plane && inside(a) && inside(b))
        .then(|| (usize::try_from(a / 2).ok(), usize::try_from(b / 2).ok()))
        .and_then(|(x, y)| Some((x?, y?)))
}

/// Returns `a + b`.
fn add(a: Vector, b: Vector) -> Vector {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// Returns `a · k`.
fn scale(a: Vector, k: i64) -> Vector {
    a.map(|c| c * k)
}

/// Returns the dot product of `a` and `b`.
fn dot(a: Vector, b: Vector) -> i64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Returns `value` as `i64`; cube sizes are small.
fn to_i64(value: usize) -> i64 {
    i64::try_from(value).expect("cube sizes fit in i64")
}

/// Returns `value` as `f32` for layout coordinates.
#[expect(clippy::cast_precision_loss, reason = "layout coordinates are small")]
fn to_f32(value: usize) -> f32 {
    value as f32
}
