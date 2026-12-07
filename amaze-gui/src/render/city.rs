//! Rendering cities: roads by class, sidewalks, buildings shaded by height, parks and
//! water.

use amaze::city::{CityGrid, CityTile, RoadClass};
use amaze::preamble::*;
use eframe::egui::{self, Color32, ColorImage, Painter, Pos2};

use super::Thumbnail;
use crate::MyApp;

/// Draws the city from its texture, one texel per tile.
pub(crate) fn render_city(painter: &Painter, app: &mut MyApp) -> Thumbnail {
    let city = &app.city;
    let texture = app
        .texture
        .get(painter.ctx(), app.map_version, || draw_tiles(city))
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
pub(super) fn draw_tiles(city: &CityGrid) -> ColorImage {
    let mut image = ColorImage::filled([city.width(), city.height()], Color32::BLACK);
    for (coord, tile) in city.iter() {
        image[(coord.x, coord.y)] = colour(tile);
    }

    image
}

/// Returns the fill of a city tile.
fn colour(tile: CityTile) -> Color32 {
    match tile {
        CityTile::Empty => Color32::from_rgb(0x2B, 0x33, 0x2B),
        CityTile::Road(RoadClass::Highway) => Color32::from_rgb(0x4A, 0x4E, 0x55),
        CityTile::Road(RoadClass::Arterial) => Color32::from_rgb(0x5C, 0x61, 0x69),
        CityTile::Road(RoadClass::Street) => Color32::from_rgb(0x70, 0x75, 0x7D),
        CityTile::Road(RoadClass::Alley) => Color32::from_rgb(0x86, 0x8A, 0x90),
        CityTile::Sidewalk => Color32::from_rgb(0xB8, 0xB4, 0xA8),
        CityTile::Building { height, .. } => {
            let lift = height.min(12) * 8;
            Color32::from_rgb(0x8E + lift, 0x5A + lift / 2, 0x46 + lift / 3)
        }
        CityTile::Park => Color32::from_rgb(0x5E, 0x9B, 0x4F),
        CityTile::Water => Color32::from_rgb(0x3C, 0x6E, 0xAA),
        CityTile::Plaza => Color32::from_rgb(0xD8, 0xCC, 0xA8),
        CityTile::Wall => Color32::from_rgb(0x6B, 0x5B, 0x4A),
    }
}
