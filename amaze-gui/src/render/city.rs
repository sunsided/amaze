//! Rendering cities: roads by class, sidewalks, buildings shaded by height, parks and
//! water, with start, goal and the walking route between them.

use amaze::city::CityGrid;
use amaze::dungeon::solve_bfs;
use amaze::preamble::{GetCoordinateBounds2D, GridCoord2D, PassabilityGrid};
use eframe::egui::{self, Color32, ColorImage, Painter, Pos2, Response};

use super::{Thumbnail, cell_at, cell_rect};
use crate::MyApp;
use crate::map_theme::MapPalette;

/// Draws the city from its texture, picks start and goal on walkable tiles and marks the
/// walking route and the hovered tile on top.
pub(crate) fn render_city(painter: &Painter, response: &Response, app: &mut MyApp) -> Thumbnail {
    let texture_key = app.texture_key();
    let palette = app.map_theme.palette();
    let city = &app.city;
    let (width, height) = (city.width(), city.height());
    let walkable = |c: GridCoord2D| city.get(c).is_some_and(amaze::city::CityTile::is_walkable);
    let hovered = response
        .hover_pos()
        .and_then(|p| cell_at(&app.camera, p, width, height))
        .map(|(x, y)| GridCoord2D::new(x, y))
        .filter(|&c| walkable(c));
    if response.clicked()
        && let Some(clicked) = hovered
    {
        super::pick(&mut app.start_cell, &mut app.end_cell, clicked);
    }

    let texture = app
        .texture
        .get(painter.ctx(), texture_key, || draw_tiles(city, palette))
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
                    solve_bfs(&PassabilityGrid::from(city), start, end)
                        .map(|path| path.cells().iter().map(|c| c.y * width + c.x).collect())
                        .unwrap_or_default()
                },
            )
            .cells(),
        _ => &[],
    };
    let marks = route
        .iter()
        .map(|&i| (GridCoord2D::new(i % width, i / width), palette.route))
        .chain(hovered.map(|c| (c, palette.hover)))
        .chain(app.start_cell.map(|c| (c, palette.start)))
        .chain(app.end_cell.map(|c| (c, palette.goal)));
    for (coord, colour) in marks {
        painter.rect_filled(cell_rect(&app.camera, coord.x, coord.y), 0.0, colour);
    }

    Thumbnail {
        texture,
        world: egui::Rect::from_min_max(Pos2::ZERO, app.camera.extent().to_pos2()),
    }
}

/// Draws the city with one texel per tile.
pub(crate) fn draw_tiles(city: &CityGrid, palette: &MapPalette) -> ColorImage {
    let mut image = ColorImage::filled([city.width(), city.height()], Color32::BLACK);
    for (coord, tile) in city.iter() {
        image[(coord.x, coord.y)] = palette.city(tile);
    }

    image
}
