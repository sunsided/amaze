//! Rendering hexagonal mazes, with start, end and solution.

use amaze::preamble::*;
use eframe::{egui, epaint::Color32};

use crate::*;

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

#[cfg(feature = "generators-hex")]
pub(crate) fn render_hex_maze(ui: &mut egui::Ui, app: &mut MyApp, ctx: &egui::Context) {
    let hex_maze = app.hex_maze.lock().unwrap();
    let Some(maze) = hex_maze.as_ref() else {
        return;
    };

    let base_cell_size = 30.0;
    let cell_size = base_cell_size * app.zoom;

    // `cell_size` is the vertex-to-vertex diameter of a pointy-top hex,
    // so the circumradius (center-to-vertex) is half of it.
    let radius = cell_size * 0.5;
    // Pointy-top hex tiling:
    //   horizontal spacing between neighbor centers = sqrt(3) * radius (= hex width)
    //   vertical spacing between row centers        = 1.5 * radius
    let spacing_x = radius * f32::sqrt(3.0);
    let spacing_y = radius * 1.5;

    // Pointy-top axial layout forms a parallelogram: the rightmost cell in
    // the last row is shifted `(height-1) * 0.5` hex-widths further right
    // than the rightmost cell in the first row.
    let skew = ((maze.height() as f32) - 1.0).max(0.0) * spacing_x * 0.5;
    let total_width = (maze.width() as f32) * spacing_x + skew;
    let total_height = (maze.height() as f32 - 1.0) * spacing_y + 2.0 * radius;

    let available_size = ui.available_size();
    let (_response, painter) = ui.allocate_painter(available_size, egui::Sense::hover());
    let available_rect = _response.rect;

    if app.auto_fit_pending {
        let padding = 24.0;
        // `total_width`/`total_height` are computed from `cell_size`, which
        // already includes the current `app.zoom`. So `fit_w`/`fit_h` are the
        // multiplicative factors to apply to the current zoom to make the maze
        // fit the viewport.
        let fit_w = (available_size.x - padding).max(32.0) / total_width;
        let fit_h = (available_size.y - padding).max(32.0) / total_height;
        app.zoom = (app.zoom * fit_w.min(fit_h)).clamp(0.1, 5.0);
        app.auto_fit_pending = false;
    }

    let center = available_rect.center();
    let maze_top_left = egui::pos2(
        center.x - total_width / 2.0 + app.pan.x,
        center.y - total_height / 2.0 + app.pan.y,
    );

    // Hex hit-testing: given a mouse position, find the cell whose center is
    // nearest. Since hex tiles form a Voronoi of their centers, nearest-center
    // is exactly point-in-hex.
    let cell_center = |q: isize, r: isize| -> egui::Pos2 {
        let row_shift = (r as f32) * spacing_x * 0.5;
        egui::pos2(
            maze_top_left.x + (q as f32) * spacing_x + row_shift + spacing_x * 0.5,
            maze_top_left.y + (r as f32) * spacing_y + radius,
        )
    };
    let hover_pos = ctx
        .input(|i| i.pointer.hover_pos())
        .filter(|p| app.canvas.contains(*p));
    let hovered_coord: Option<HexCoord> = hover_pos.and_then(|m| {
        let r_approx = ((m.y - maze_top_left.y - radius) / spacing_y).round() as isize;
        let mut best: Option<(HexCoord, f32)> = None;
        for dr in -1..=1 {
            let r = r_approx + dr;
            if r < 0 || r as usize >= maze.height() {
                continue;
            }
            let q_approx =
                ((m.x - maze_top_left.x - spacing_x * 0.5 - (r as f32) * spacing_x * 0.5)
                    / spacing_x)
                    .round() as isize;
            for dq in -1..=1 {
                let q = q_approx + dq;
                if q < 0 || q as usize >= maze.width() {
                    continue;
                }
                let c = cell_center(q, r);
                let d2 = (m.x - c.x).powi(2) + (m.y - c.y).powi(2);
                // Discard candidates outside the circumscribed circle; nearest-
                // center within that radius is always the containing hex.
                if d2 > radius * radius {
                    continue;
                }
                if best.is_none_or(|(_, bd)| d2 < bd) {
                    best = Some((HexCoord::new(q, r), d2));
                }
            }
        }
        best.map(|(c, _)| c)
    });

    if ctx.input(|i| i.pointer.any_click())
        && let Some(clicked) = hovered_coord
    {
        if app.hex_start_cell.is_none() || app.hex_end_cell.is_some() {
            app.hex_start_cell = Some(clicked);
            app.hex_end_cell = None;
        } else {
            app.hex_end_cell = Some(clicked);
        }
    }

    let solution: Option<std::collections::HashSet<HexCoord>> =
        if let (Some(s), Some(e)) = (app.hex_start_cell, app.hex_end_cell) {
            bfs_hex_solve(maze, s, e)
        } else {
            None
        };

    let stroke = egui::Stroke::new(2.0_f32, Color32::BLACK);

    // Alternating cell fills. Hex grids can't be 2-colored with all neighbors
    // distinct, so we use a 3-coloring based on axial coords: `(q - r) mod 3`.
    // For each axial neighbor direction the delta of `q - r` is ±1 or ±2,
    // which is never 0 mod 3, so no two adjacent hexes share a shade — the
    // true analog of the rectangular `(x + y) % 2` checkerboard.
    //
    // We draw all hex fills as a single raw `Mesh`. Perimeter vertex
    // *positions* are snapped to a fine sub-pixel grid so neighboring cells
    // computing "the same" world-space corner from different centers end up
    // with bit-identical positions, which keeps the rasterizer from leaving
    // sub-pixel seams between them. We intentionally do *not* share the
    // vertices themselves across cells, because neighbors carry different
    // colors. Using a raw mesh also bypasses egui's AA feathering (which
    // only applies to path-based shapes), eliminating the other source of
    // inter-cell seams. Walls are still drawn as AA line segments on top.
    let fill_shades = [
        Color32::from_rgb(240, 240, 240),
        Color32::from_rgb(228, 228, 228),
        Color32::from_rgb(216, 216, 216),
    ];

    let angles: [f32; 6] = [
        std::f32::consts::FRAC_PI_6,
        std::f32::consts::FRAC_PI_6 * 3.0,
        std::f32::consts::FRAC_PI_6 * 5.0,
        std::f32::consts::FRAC_PI_6 * 7.0,
        std::f32::consts::FRAC_PI_6 * 9.0,
        std::f32::consts::FRAC_PI_6 * 11.0,
    ];

    let snap_scale = 8.0;
    let snap = |pos: egui::Pos2| -> egui::Pos2 {
        egui::pos2(
            (pos.x * snap_scale).round() / snap_scale,
            (pos.y * snap_scale).round() / snap_scale,
        )
    };

    let mut fill_mesh = egui::epaint::Mesh::default();

    // First pass: build the combined fill mesh and remember each cell's
    // perimeter vertex positions for the wall-drawing pass. We keep the
    // original (unsnapped) f32 positions for walls so they still sit exactly
    // on their geometric cell boundaries.
    let mut cell_vertices: Vec<[egui::Pos2; 6]> = Vec::with_capacity(maze.width() * maze.height());

    for r in 0..maze.height() {
        for q in 0..maze.width() {
            // Pointy-top axial layout: each row is cumulatively shifted
            // half a hex further right, so axial neighbor deltas
            // (SE = (0, +1), SW = (-1, +1), …) match the rendered geometry.
            let row_shift = (r as f32) * spacing_x * 0.5;
            let cx = maze_top_left.x + (q as f32) * spacing_x + row_shift + spacing_x * 0.5;
            let cy = maze_top_left.y + (r as f32) * spacing_y + radius;

            let vertices: [egui::Pos2; 6] = angles.map(|angle| {
                egui::pos2(
                    cx + cell_size * 0.5 * angle.cos(),
                    cy + cell_size * 0.5 * angle.sin(),
                )
            });

            let shade_idx = (q as isize - r as isize).rem_euclid(3) as usize;
            let coord_here = HexCoord::new(q as isize, r as isize);
            let in_solution = solution.as_ref().is_some_and(|p| p.contains(&coord_here));
            let fill_color = if Some(coord_here) == app.hex_start_cell {
                Color32::from_rgb(255, 200, 200)
            } else if Some(coord_here) == app.hex_end_cell {
                Color32::from_rgb(200, 200, 255)
            } else if in_solution {
                Color32::from_rgb(180, 230, 180)
            } else if hovered_coord == Some(coord_here) {
                Color32::from_rgb(255, 255, 200)
            } else {
                fill_shades[shade_idx]
            };

            let base = fill_mesh.vertices.len() as u32;
            // Center vertex.
            fill_mesh.vertices.push(egui::epaint::Vertex {
                pos: egui::pos2(cx, cy),
                uv: egui::epaint::WHITE_UV,
                color: fill_color,
            });
            // 6 perimeter vertices at snapped positions so neighboring
            // cells' shared edges line up pixel-exactly.
            for v in &vertices {
                fill_mesh.vertices.push(egui::epaint::Vertex {
                    pos: snap(*v),
                    uv: egui::epaint::WHITE_UV,
                    color: fill_color,
                });
            }

            let center_idx = base;
            for i in 0..6u32 {
                fill_mesh.indices.push(center_idx);
                fill_mesh.indices.push(base + 1 + i);
                fill_mesh.indices.push(base + 1 + ((i + 1) % 6));
            }

            cell_vertices.push(vertices);
        }
    }

    painter.add(egui::Shape::Mesh(fill_mesh.into()));

    // Second pass: walls on top.
    let wall_dirs = [
        Direction6::EAST,
        Direction6::SE,
        Direction6::SW,
        Direction6::WEST,
        Direction6::NW,
        Direction6::NE,
    ];
    // Vertex indices are ordered clockwise starting at 30° (lower-right) in
    // egui's y-down screen space:
    //   0 = lower-right, 1 = bottom,      2 = lower-left,
    //   3 = upper-left,  4 = top,         5 = upper-right.
    // Each entry is the vertex pair forming the edge of the matching wall in
    // `wall_dirs`.
    let edges = [
        (5usize, 0usize), // EAST  – right vertical edge
        (0, 1),           // SE    – lower-right slanted edge
        (1, 2),           // SW    – lower-left slanted edge
        (2, 3),           // WEST  – left vertical edge
        (3, 4),           // NW    – upper-left slanted edge
        (4, 5),           // NE    – upper-right slanted edge
    ];

    for r in 0..maze.height() {
        for q in 0..maze.width() {
            let coord = HexCoord::new(q as isize, r as isize);
            let wall = maze.get(coord).expect("coord in bounds");
            let vertices = &cell_vertices[r * maze.width() + q];

            for (i, &dir) in wall_dirs.iter().enumerate() {
                if wall.contains(dir) {
                    let (a, b) = edges[i];
                    painter.line_segment([vertices[a], vertices[b]], stroke);
                }
            }
        }
    }
}
