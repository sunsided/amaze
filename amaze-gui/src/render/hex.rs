//! Rendering hexagonal mazes, with start, end and solution.

use amaze::preamble::{Direction6, HexCoord, Wall6Grid};
use eframe::egui::{self, Color32, Mesh, Painter, Response};

use super::MazeMesh;
use crate::MyApp;
use crate::camera::Camera;

/// Returns the cells on a shortest passage route from `start` to `end`, both included,
/// as an unordered set.
///
/// Returns `None` if a cell is outside the maze or `end` is unreachable.
pub(crate) fn bfs_hex_solve(
    maze: &Wall6Grid,
    start: HexCoord,
    end: HexCoord,
) -> Option<std::collections::HashSet<HexCoord>> {
    use std::collections::{HashMap, HashSet, VecDeque};
    if maze.get(start).is_none() || maze.get(end).is_none() {
        return None;
    }
    let mut queue = VecDeque::new();
    let mut parent: HashMap<HexCoord, HexCoord> = HashMap::new();
    let mut seen: HashSet<HexCoord> = HashSet::new();
    seen.insert(start);
    queue.push_back(start);
    while let Some(cell) = queue.pop_front() {
        if cell == end {
            let mut path: HashSet<HexCoord> = HashSet::new();
            let mut cur = end;
            path.insert(cur);
            while cur != start {
                let p = *parent.get(&cur)?;
                path.insert(p);
                cur = p;
            }
            return Some(path);
        }
        for next in maze.open_neighbors(cell) {
            if !seen.contains(&next) {
                seen.insert(next);
                parent.insert(next, cell);
                queue.push_back(next);
            }
        }
    }
    None
}

/// Horizontal distance between neighbouring hex centres, in cell diameters.
const SPACING_X: f32 = 0.866_025_4;

/// Vertical distance between hex rows, in cell diameters.
const SPACING_Y: f32 = 0.75;

/// The six walls of a pointy-top hex with the corners they join, clockwise from the
/// lower-right corner at 30°: corner `i` sits at angle `30° + 60° i`.
const EDGES: [(Direction6, usize, usize); 6] = [
    (Direction6::EAST, 5, 0),
    (Direction6::SE, 0, 1),
    (Direction6::SW, 1, 2),
    (Direction6::WEST, 2, 3),
    (Direction6::NW, 3, 4),
    (Direction6::NE, 4, 5),
];

/// Returns the size of a `width × height` hex maze in world units: one unit is a cell's
/// corner-to-corner diameter, and rows shift half a cell right each.
#[expect(
    clippy::cast_precision_loss,
    reason = "grid sizes are far below f32 precision"
)]
pub(crate) fn hex_extent(width: usize, height: usize) -> egui::Vec2 {
    let rows = height.saturating_sub(1) as f32;

    egui::vec2(
        width as f32 * SPACING_X + rows * SPACING_X / 2.0,
        rows * SPACING_Y + 1.0,
    )
}

/// Returns the world position of the centre of hex `(q, r)`.
#[expect(
    clippy::cast_precision_loss,
    reason = "grid sizes are far below f32 precision"
)]
fn centre(q: isize, r: isize) -> egui::Pos2 {
    egui::pos2(
        (q as f32 + r as f32 / 2.0 + 0.5) * SPACING_X,
        r as f32 * SPACING_Y + 0.5,
    )
}

/// Returns the world position of the centre of the hex in column `q`, row `r`.
pub(crate) fn centre_of(q: usize, r: usize) -> egui::Pos2 {
    let index = |n: usize| isize::try_from(n).expect("hex mazes are small");
    centre(index(q), index(r))
}

/// Returns the hex under the world point `world`: the one with the nearest centre, which
/// for a hex tiling is the one containing it.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_possible_wrap,
    reason = "rounded positions of a small grid"
)]
pub(crate) fn hex_at(world: egui::Pos2, width: usize, height: usize) -> Option<HexCoord> {
    let row = ((world.y - 0.5) / SPACING_Y).round() as isize;
    let mut best: Option<(HexCoord, f32)> = None;
    for r in row - 1..=row + 1 {
        let column = (world.x / SPACING_X - 0.5 - r as f32 / 2.0).round() as isize;
        for q in column - 1..=column + 1 {
            let inside = (0..width as isize).contains(&q) && (0..height as isize).contains(&r);
            let distance = (world - centre(q, r)).length_sq();
            if inside && distance <= 0.25 && best.is_none_or(|(_, d)| distance < d) {
                best = Some((HexCoord::new(q, r), distance));
            }
        }
    }

    best.map(|(hex, _)| hex)
}

/// Returns the rows and, per row, the columns of hexes the camera shows.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_possible_wrap,
    reason = "rounded positions of a small grid"
)]
fn visible_hexes(
    camera: &Camera,
    width: usize,
    height: usize,
) -> Vec<(isize, std::ops::Range<isize>)> {
    let world = camera.visible_world();
    let (w, h) = (width as isize, height as isize);
    let rows = (((world.min.y - 1.0) / SPACING_Y).floor() as isize).max(0)
        ..(((world.max.y) / SPACING_Y).ceil() as isize + 1).min(h);

    rows.map(|r| {
        let shift = r as f32 / 2.0 + 0.5;
        let first = ((world.min.x / SPACING_X - shift).floor() as isize - 1).max(0);
        let last = ((world.max.x / SPACING_X - shift).ceil() as isize + 2).min(w);
        (r, first..last.max(first))
    })
    .collect()
}

/// Draws the hex maze as one mesh of the visible cells, picks start and goal on click and
/// shows the route between them.
#[cfg(feature = "generators-hex")]
pub(crate) fn render_hex_maze(painter: &Painter, response: &Response, app: &mut MyApp) {
    let guard = app.hex_maze.lock().unwrap();
    let Some(maze) = guard.as_ref() else {
        return;
    };

    let (width, height) = (maze.width(), maze.height());
    let hovered = response
        .hover_pos()
        .and_then(|p| hex_at(app.camera.to_world(p), width, height));
    if response.clicked()
        && let Some(clicked) = hovered
    {
        super::pick(&mut app.hex_start_cell, &mut app.hex_end_cell, clicked);
    }

    let index = |hex: HexCoord| usize::try_from(hex.r * width.cast_signed() + hex.q).unwrap_or(0);
    let route = match (app.hex_start_cell, app.hex_end_cell) {
        (Some(start), Some(end)) => Some(app.route.get(
            (app.map_version, index(start), index(end)),
            width * height,
            || {
                bfs_hex_solve(maze, start, end)
                    .map(|cells| cells.into_iter().map(index).collect())
                    .unwrap_or_default()
            },
        )),
        _ => None,
    };

    let palette = app.map_theme.palette();
    let fill = |hex: HexCoord| {
        if Some(hex) == app.hex_start_cell {
            palette.start
        } else if Some(hex) == app.hex_end_cell {
            palette.goal
        } else if route.is_some_and(|r| r.contains(index(hex))) {
            palette.route
        } else if hovered == Some(hex) {
            palette.hover
        } else {
            palette.cells[usize::try_from((hex.q - hex.r).rem_euclid(3)).unwrap_or(0)]
        }
    };

    let corners = corners();
    let visible = visible_hexes(&app.camera, width, height);
    let mut mesh = MazeMesh::default();
    for (r, columns) in &visible {
        for q in columns.clone() {
            let hex = HexCoord::new(q, *r);
            add_hex(
                &mut mesh.cells,
                &app.camera,
                centre(q, *r),
                &corners,
                fill(hex),
            );
        }
    }

    add_walls(&mut mesh, &app.camera, maze, &visible, palette);
    mesh.paint(painter);
}

/// Adds the walls of the `visible` cells of `maze` to `mesh`, about 7 % of a cell wide
/// and between 1 and 3 points thick.
#[cfg(feature = "generators-hex")]
fn add_walls(
    mesh: &mut MazeMesh,
    camera: &Camera,
    maze: &Wall6Grid,
    visible: &[(isize, std::ops::Range<isize>)],
    palette: &crate::map_theme::MapPalette,
) {
    let corners = corners();
    let thickness = (camera.scale() * 0.07).clamp(1.0, 3.0);
    for (r, columns) in visible {
        for q in columns.clone() {
            let hex = HexCoord::new(q, *r);
            let Some(walls) = maze.get(hex) else {
                continue;
            };

            let at = |i: usize| camera.to_screen(centre(q, *r) + corners[i]);
            for (side, a, b) in EDGES {
                if walls.contains(side) {
                    mesh.wall(at(a), at(b), thickness, palette);
                }
            }
        }
    }
}

/// Returns the corners of a pointy-top hex one unit across, relative to its centre.
fn corners() -> [egui::Vec2; 6] {
    std::array::from_fn(|i| {
        #[expect(clippy::cast_precision_loss, reason = "i is below six")]
        let angle = std::f32::consts::FRAC_PI_6 * (1.0 + 2.0 * i as f32);
        egui::vec2(angle.cos(), angle.sin()) * 0.5
    })
}

/// Calls `visit` with the column, row and index of every hex the camera shows in a
/// `width × height` maze.
pub(crate) fn for_visible(
    camera: &Camera,
    width: usize,
    height: usize,
    mut visit: impl FnMut(isize, isize, usize),
) {
    for (r, columns) in visible_hexes(camera, width, height) {
        for q in columns {
            if let (Ok(column), Ok(row)) = (usize::try_from(q), usize::try_from(r)) {
                visit(q, r, row * width + column);
            }
        }
    }
}

/// Adds the hex in column `q`, row `r`, filled with `colour`, to `mesh`.
pub(crate) fn add_cell(mesh: &mut Mesh, camera: &Camera, q: isize, r: isize, colour: Color32) {
    add_hex(mesh, camera, centre(q, r), &corners(), colour);
}

/// Adds the hex around the world point `centre` to `mesh` as a fan of six triangles.
fn add_hex(
    mesh: &mut Mesh,
    camera: &Camera,
    centre: egui::Pos2,
    corners: &[egui::Vec2; 6],
    colour: Color32,
) {
    let base = u32::try_from(mesh.vertices.len()).expect("meshes stay below 4 billion vertices");
    mesh.colored_vertex(camera.to_screen(centre), colour);
    for corner in corners {
        mesh.colored_vertex(camera.to_screen(centre + *corner), colour);
    }

    for i in 0..6 {
        mesh.add_triangle(base, base + 1 + i, base + 1 + (i + 1) % 6);
    }
}
