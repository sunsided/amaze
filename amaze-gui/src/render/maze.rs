//! Rendering square mazes, with start, goal and the route between them.

use amaze::preamble::{BfsSolver, Direction4, GridCoord2D, MazeSolver, Wall4Grid};
use eframe::egui::{self, Color32, ColorImage, Painter, Pos2, Response};

use super::{MazeMesh, RouteCache, Thumbnail, cell_at, cell_rect, visible_cells};
use crate::MyApp;
use crate::camera::Camera;
use crate::map_theme::MapPalette;

/// Returns the hovered cell of a `width × height` maze as `(x, y)`, and on a click picks
/// it as the next `start` or `goal`.
fn hover_and_pick(
    response: &Response,
    camera: &Camera,
    (width, height): (usize, usize),
    start: &mut Option<GridCoord2D>,
    goal: &mut Option<GridCoord2D>,
) -> Option<(usize, usize)> {
    let hovered = response
        .hover_pos()
        .and_then(|p| cell_at(camera, p, width, height));
    if response.clicked()
        && let Some((x, y)) = hovered
    {
        super::pick(start, goal, GridCoord2D::new(x, y));
    }

    hovered
}

/// Returns the route from `start` to `end` from `cache`, solved with BFS once per map
/// `version` and pair of picks.
fn solved_route<'a>(
    cache: &'a mut RouteCache,
    version: u64,
    maze: &Wall4Grid,
    start: GridCoord2D,
    end: GridCoord2D,
) -> &'a RouteCache {
    let (width, height) = (maze.width(), maze.height());
    cache.get(
        (version, start.y * width + start.x, end.y * width + end.x),
        width * height,
        || {
            BfsSolver
                .solve(maze, start, end)
                .map(|path| path.cells().iter().map(|c| c.y * width + c.x).collect())
                .unwrap_or_default()
        },
    )
}

/// Draws the maze from the texture of `thumbnail`, then fills the cells `marked`, given
/// as `(x, y)`, with their colour from `fill`.
fn draw_textured(
    painter: &Painter,
    camera: &Camera,
    thumbnail: &Thumbnail,
    marked: impl Iterator<Item = (usize, usize)>,
    fill: &impl Fn(usize, usize) -> Color32,
) {
    painter.image(
        thumbnail.texture,
        egui::Rect::from_min_max(
            camera.to_screen(thumbnail.world.min),
            camera.to_screen(thumbnail.world.max),
        ),
        egui::Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    for (x, y) in marked {
        painter.rect_filled(cell_rect(camera, x, y), 0.0, fill(x, y));
    }
}

/// Cell side in points below which the maze is drawn from its texture.
const TEXTURE_BELOW: f32 = 6.0;

/// Draws the square maze, picks start and goal on click and shows the route between them.
pub(crate) fn render_maze(
    painter: &Painter,
    response: &Response,
    app: &mut MyApp,
) -> Option<Thumbnail> {
    let maze = app.maze.lock().unwrap();
    let texture_key = app.texture_key();
    let (width, height) = (maze.width(), maze.height());
    let hovered = hover_and_pick(
        response,
        &app.camera,
        (width, height),
        &mut app.start_cell,
        &mut app.end_cell,
    );
    let route = match (app.start_cell, app.end_cell) {
        (Some(start), Some(end)) => Some(solved_route(
            &mut app.route,
            app.map_version,
            &maze,
            start,
            end,
        )),
        _ => None,
    };

    let palette = app.map_theme.palette();
    let fill = |x: usize, y: usize| {
        let coord = GridCoord2D::new(x, y);
        if Some(coord) == app.start_cell {
            palette.start
        } else if Some(coord) == app.end_cell {
            palette.goal
        } else if route.is_some_and(|r| r.contains(y * width + x)) {
            palette.route
        } else if hovered == Some((x, y)) {
            palette.hover
        } else {
            palette.checker(x, y)
        }
    };

    // The block texture is only needed for the zoomed-out view and the minimap; drawing
    // it every frame of an animation would cost more than the mesh.
    let textured = app.camera.scale() < TEXTURE_BELOW;
    if !textured && app.camera.viewport().contains_rect(app.camera.map_rect()) {
        draw_mesh(painter, &app.camera, &maze, &fill, palette);
        return None;
    }

    let thumbnail = Thumbnail {
        texture: app
            .texture
            .get(painter.ctx(), texture_key, || draw_blocks(&maze, palette))
            .id(),
        world: block_world(width, height),
    };
    if textured {
        let marked = route
            .map(super::RouteCache::cells)
            .unwrap_or_default()
            .iter()
            .map(|&i| (i % width, i / width))
            .chain(app.start_cell.map(|c| (c.x, c.y)))
            .chain(app.end_cell.map(|c| (c.x, c.y)));
        draw_textured(painter, &app.camera, &thumbnail, marked, &fill);

        return Some(thumbnail);
    }

    draw_mesh(painter, &app.camera, &maze, &fill, palette);

    Some(thumbnail)
}

/// Draws the visible cells, filled by `fill`, and their walls as one mesh.
fn draw_mesh(
    painter: &Painter,
    camera: &crate::camera::Camera,
    maze: &Wall4Grid,
    fill: &impl Fn(usize, usize) -> Color32,
    palette: &MapPalette,
) {
    let (width, height) = (maze.width(), maze.height());
    let mut mesh = MazeMesh::default();
    let (columns, rows) = visible_cells(camera, width, height);
    for y in rows.clone() {
        for x in columns.clone() {
            mesh.cells
                .add_colored_rect(cell_rect(camera, x, y), fill(x, y));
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
                    mesh.wall(a, b, thickness, palette);
                }
            }
        }
    }

    mesh.paint(painter);
}

/// Draws the maze as blocks, `2w+1` by `2h+1` texels: a texel per cell, per wall and per
/// corner, so walls stay visible when a cell is a few pixels wide.
pub(crate) fn draw_blocks(maze: &Wall4Grid, palette: &MapPalette) -> ColorImage {
    let (width, height) = (2 * maze.width() + 1, 2 * maze.height() + 1);
    let mut image = ColorImage::filled([width, height], palette.wall);
    for y in 0..maze.height() {
        for x in 0..maze.width() {
            let walls = maze[GridCoord2D::new(x, y)];
            let colour = palette.checker(x, y);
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
