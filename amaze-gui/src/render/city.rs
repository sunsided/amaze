//! Rendering cities: roads by class, sidewalks, buildings shaded by height, parks and
//! water.

use amaze::city::CityGrid;
use amaze::preamble::*;
use eframe::egui::{self, Color32, ColorImage, Painter, Pos2};

use super::Thumbnail;
use crate::MyApp;
use crate::map_theme::MapPalette;

/// Draws the city from its texture, one texel per tile.
pub(crate) fn render_city(painter: &Painter, app: &mut MyApp) -> Thumbnail {
    let city = &app.city;
    let palette = app.map_theme.palette();
    let texture = app
        .texture
        .get(painter.ctx(), app.texture_key(), || {
            draw_tiles(city, palette)
        })
        .id();
    painter.image(
        texture,
        app.camera.map_rect(),
        egui::Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );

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
