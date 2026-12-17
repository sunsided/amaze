//! Tests of Penrose tilings.

use crate::generators::{MazeGenerator, Wilson};
use crate::topology::{MeshTopology, Topology, component_labels};

#[test]
#[expect(
    clippy::cast_possible_truncation,
    reason = "the angle is rounded and lies in 0..=90 degrees"
)]
fn rhombi_have_unit_sides_and_two_shapes() {
    let tiling = MeshTopology::penrose(5);
    let mut angles = Vec::new();
    for cell in tiling.cells() {
        let p = tiling.cell_polygon(cell);
        for i in 0..4 {
            let (a, b) = (p[i], p[(i + 1) % 4]);
            assert!(
                ((a.x - b.x).hypot(a.y - b.y) - 1.0).abs() < 1e-3,
                "cell {cell}"
            );
        }

        let (u, v) = (
            (p[1].x - p[0].x, p[1].y - p[0].y),
            (p[3].x - p[0].x, p[3].y - p[0].y),
        );
        let angle = (u.0 * v.0 + u.1 * v.1).clamp(-1.0, 1.0).acos().to_degrees();
        angles.push(angle.min(180.0 - angle).round() as i32);
    }

    angles.sort_unstable();
    angles.dedup();
    assert_eq!(angles, [36, 72]);
}

#[test]
fn the_patch_is_connected_and_mazes_span_it() {
    let tiling = MeshTopology::penrose(4);
    assert_eq!(component_labels(&tiling).1, 1);

    let maze = Wilson::new(3).generate(tiling.clone());
    let passages: usize = tiling
        .cells()
        .map(|c| maze.open_neighbours(c).count())
        .sum();
    assert_eq!(passages, 2 * (tiling.cell_count() - 1));
}

#[test]
#[expect(
    clippy::cast_precision_loss,
    reason = "the cell counts are far below 2^52"
)]
fn cells_grow_by_phi_squared() {
    let counts: Vec<usize> = (3..=6)
        .map(|n| MeshTopology::penrose(n).cell_count())
        .collect();
    for pair in counts.windows(2) {
        let ratio = pair[1] as f64 / pair[0] as f64;
        assert!((2.3..2.9).contains(&ratio), "{counts:?}");
    }
}
