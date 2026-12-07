//! Rendering tile dungeons, with start, goal and the route between them.

use amaze::dungeon::{TileType, solve_bfs};
use amaze::preamble::*;
use eframe::egui::{self, Color32, ColorImage, Painter, Pos2, Response};

use super::{GOAL, HOVER, ROUTE, START, Thumbnail, cell_at, cell_rect};
use crate::MyApp;

/// Fill of the dungeon's exit.
const EXIT: Color32 = Color32::from_rgb(255, 215, 0);

/// Draws the dungeon from its texture, picks start and goal on floor tiles and marks the
/// route, the exit and the hovered tile on top.
pub(crate) fn render_dungeon(painter: &Painter, response: &Response, app: &mut MyApp) -> Thumbnail {
    let dungeon = app.dungeon.lock().unwrap();
    let (width, height) = (dungeon.width(), dungeon.height());
    let hovered = response
        .hover_pos()
        .and_then(|p| cell_at(&app.camera, p, width, height))
        .map(|(x, y)| GridCoord2D::new(x, y));
    if response.clicked()
        && let Some(clicked) = hovered
        && dungeon.get(clicked) == Some(TileType::Floor)
    {
        super::pick(&mut app.start_cell, &mut app.end_cell, clicked);
    }

    let texture = app
        .texture
        .get(painter.ctx(), app.map_version, || draw_tiles(&dungeon))
        .id();
    painter.image(
        texture,
        app.camera.map_rect(),
        egui::Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );

    let route = match (app.start_cell, app.end_cell) {
        (Some(start), Some(end)) => app
            .route
            .get(
                (
                    app.map_version,
                    start.y * width + start.x,
                    end.y * width + end.x,
                ),
                width * height,
                || {
                    solve_bfs(&PassabilityGrid::from(&*dungeon), start, end)
                        .map(|path| path.cells().iter().map(|c| c.y * width + c.x).collect())
                        .unwrap_or_default()
                },
            )
            .cells(),
        _ => &[],
    };
    let marks = route
        .iter()
        .map(|&i| (GridCoord2D::new(i % width, i / width), ROUTE))
        .chain(dungeon.exit().map(|c| (c, EXIT)))
        .chain(
            hovered
                .filter(|&c| dungeon.get(c) == Some(TileType::Floor))
                .map(|c| (c, HOVER)),
        )
        .chain(app.start_cell.map(|c| (c, START)))
        .chain(app.end_cell.map(|c| (c, GOAL)));
    for (coord, colour) in marks {
        painter.rect_filled(cell_rect(&app.camera, coord.x, coord.y), 0.0, colour);
    }

    Thumbnail {
        texture,
        world: egui::Rect::from_min_max(Pos2::ZERO, app.camera.extent().to_pos2()),
    }
}

/// Draws the dungeon with one texel per tile.
pub(super) fn draw_tiles(dungeon: &DungeonGrid) -> ColorImage {
    let (width, height) = (dungeon.width(), dungeon.height());
    let pixels = (0..height)
        .flat_map(|y| (0..width).map(move |x| GridCoord2D::new(x, y)))
        .map(|coord| colour(dungeon.get(coord).unwrap_or(TileType::Empty)))
        .collect();

    ColorImage::new([width, height], pixels)
}

/// Returns the fill of a dungeon tile.
const fn colour(tile: TileType) -> Color32 {
    match tile {
        TileType::Wall => Color32::from_rgb(40, 40, 40),
        TileType::Floor => Color32::from_rgb(220, 220, 200),
        TileType::Empty => Color32::from_rgb(10, 10, 10),
        TileType::Water => Color32::from_rgb(60, 110, 170),
    }
}
