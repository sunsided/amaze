//! Rendering square mazes, with start, goal and the route between them.

use amaze::preamble::*;
use eframe::egui::{self, Color32, ColorImage, Mesh, Painter, Pos2, Response};

use super::{GOAL, HOVER, ROUTE, START, Thumbnail, add_segment, cell_at, cell_rect, visible_cells};
use crate::MyApp;

/// Cell side in points below which the maze is drawn from its texture.
const TEXTURE_BELOW: f32 = 6.0;

/// Fill of the light checkerboard cells.
const LIGHT: Color32 = Color32::from_rgb(240, 240, 240);

/// Fill of the dark checkerboard cells.
const DARK: Color32 = Color32::from_rgb(220, 220, 220);

/// Colour of the walls.
const WALL: Color32 = Color32::BLACK;

/// Draws the square maze, picks start and goal on click and shows the route between them.
pub(crate) fn render_maze(
    painter: &Painter,
    response: &Response,
    app: &mut MyApp,
) -> Option<Thumbnail> {
    let maze = app.maze.lock().unwrap();
    let (width, height) = (maze.width(), maze.height());
    let hovered = response
        .hover_pos()
        .and_then(|p| cell_at(&app.camera, p, width, height));
    if response.clicked()
        && let Some((x, y)) = hovered
    {
        super::pick(
            &mut app.start_cell,
            &mut app.end_cell,
            GridCoord2D::new(x, y),
        );
    }

    let route = match (app.start_cell, app.end_cell) {
        (Some(start), Some(end)) => Some(app.route.get(
            (
                app.map_version,
                start.y * width + start.x,
                end.y * width + end.x,
            ),
            width * height,
            || {
                BfsSolver
                    .solve(&maze, start, end)
                    .map(|path| path.cells().iter().map(|c| c.y * width + c.x).collect())
                    .unwrap_or_default()
            },
        )),
        _ => None,
    };

    let fill = |x: usize, y: usize| {
        let coord = GridCoord2D::new(x, y);
        if Some(coord) == app.start_cell {
            START
        } else if Some(coord) == app.end_cell {
            GOAL
        } else if route.is_some_and(|r| r.contains(y * width + x)) {
            ROUTE
        } else if hovered == Some((x, y)) {
            HOVER
        } else if (x + y).is_multiple_of(2) {
            LIGHT
        } else {
            DARK
        }
    };

    // The block texture is only needed for the zoomed-out view and the minimap; drawing
    // it every frame of an animation would cost more than the mesh.
    let textured = app.camera.scale() < TEXTURE_BELOW;
    if !textured && app.camera.viewport().contains_rect(app.camera.map_rect()) {
        draw_mesh(painter, &app.camera, &maze, &fill);
        return None;
    }

    let thumbnail = Thumbnail {
        texture: app
            .texture
            .get(painter.ctx(), app.map_version, || draw_blocks(&maze))
            .id(),
        world: block_world(width, height),
    };
    if textured {
        painter.image(
            thumbnail.texture,
            egui::Rect::from_min_max(
                app.camera.to_screen(thumbnail.world.min),
                app.camera.to_screen(thumbnail.world.max),
            ),
            egui::Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        let marked = route
            .map(super::RouteCache::cells)
            .unwrap_or_default()
            .iter()
            .map(|&i| (i % width, i / width))
            .chain(app.start_cell.map(|c| (c.x, c.y)))
            .chain(app.end_cell.map(|c| (c.x, c.y)));
        for (x, y) in marked {
            painter.rect_filled(cell_rect(&app.camera, x, y), 0.0, fill(x, y));
        }

        return Some(thumbnail);
    }

    draw_mesh(painter, &app.camera, &maze, &fill);

    Some(thumbnail)
}

/// Draws the visible cells, filled by `fill`, and their walls as one mesh.
fn draw_mesh(
    painter: &Painter,
    camera: &crate::camera::Camera,
    maze: &Wall4Grid,
    fill: &impl Fn(usize, usize) -> Color32,
) {
    let (width, height) = (maze.width(), maze.height());
    let mut mesh = Mesh::default();
    let (columns, rows) = visible_cells(camera, width, height);
    for y in rows.clone() {
        for x in columns.clone() {
            mesh.add_colored_rect(cell_rect(camera, x, y), fill(x, y));
        }
    }

    let thickness = (camera.scale() * 0.07).clamp(1.0, 3.0);
    for y in rows {
        for x in columns.clone() {
            let walls = maze[GridCoord2D::new(x, y)];
            let rect = cell_rect(camera, x, y);
            // Walls are stored on both sides; each cell draws its north and west ones, and
            // the last row and column close the maze.
            for (side, a, b, own) in [
                (Direction4::NORTH, rect.left_top(), rect.right_top(), true),
                (Direction4::WEST, rect.left_top(), rect.left_bottom(), true),
                (
                    Direction4::SOUTH,
                    rect.left_bottom(),
                    rect.right_bottom(),
                    y + 1 == height,
                ),
                (
                    Direction4::EAST,
                    rect.right_top(),
                    rect.right_bottom(),
                    x + 1 == width,
                ),
            ] {
                if own && walls.contains(side) {
                    add_segment(&mut mesh, a, b, thickness, WALL);
                }
            }
        }
    }

    painter.add(mesh);
}

/// Draws the maze as blocks, `2w+1` by `2h+1` texels: a texel per cell, per wall and per
/// corner, so walls stay visible when a cell is a few pixels wide.
pub(super) fn draw_blocks(maze: &Wall4Grid) -> ColorImage {
    let (width, height) = (2 * maze.width() + 1, 2 * maze.height() + 1);
    let mut image = ColorImage::filled([width, height], WALL);
    for y in 0..maze.height() {
        for x in 0..maze.width() {
            let walls = maze[GridCoord2D::new(x, y)];
            let colour = if (x + y).is_multiple_of(2) {
                LIGHT
            } else {
                DARK
            };
            let (px, py) = (2 * x + 1, 2 * y + 1);
            image[(px, py)] = colour;
            if !walls.contains(Direction4::EAST) {
                image[(px + 1, py)] = colour;
            }

            if !walls.contains(Direction4::SOUTH) {
                image[(px, py + 1)] = colour;
            }
        }
    }

    image
}

/// Returns the world rectangle of the block texture: its texel centres for cells fall on
/// the cell centres, so it reaches a quarter cell beyond the maze on every side.
fn block_world(width: usize, height: usize) -> egui::Rect {
    #[expect(
        clippy::cast_precision_loss,
        reason = "grid sizes are far below f32 precision"
    )]
    let far = Pos2::new(width as f32 + 0.25, height as f32 + 0.25);

    egui::Rect::from_min_max(Pos2::new(-0.25, -0.25), far)
}
