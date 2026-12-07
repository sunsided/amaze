//! Rendering cities: roads by class, sidewalks, buildings shaded by height, parks and
//! water.

use amaze::city::{CityTile, RoadClass};
use amaze::preamble::*;
use eframe::{egui, epaint::Color32};

use super::dungeon::fit_zoom_to_tiles;
use crate::MyApp;

/// Side of a tile at zoom 1, in points.
const TILE: f32 = 30.0;

/// Draws the city centred on the canvas, panned and zoomed like the other maps.
pub(crate) fn render_city(ui: &mut egui::Ui, app: &mut MyApp) {
    let (width, height) = (app.city.width(), app.city.height());
    let available = ui.available_size();
    let (response, painter) = ui.allocate_painter(available, egui::Sense::hover());
    if app.auto_fit_pending {
        app.zoom = fit_zoom_to_tiles(width, height, available);
        app.auto_fit_pending = false;
    }

    let size = TILE * app.zoom;
    #[expect(clippy::cast_precision_loss, reason = "map sizes are small")]
    let extent = egui::vec2(width as f32, height as f32) * size;
    let origin = response.rect.center() - extent / 2.0 + app.pan;
    for (coord, tile) in app.city.iter() {
        #[expect(clippy::cast_precision_loss, reason = "map sizes are small")]
        let min = origin + egui::vec2(coord.x as f32, coord.y as f32) * size;
        painter.rect_filled(
            egui::Rect::from_min_size(min, egui::vec2(size, size)),
            0.0,
            colour(tile),
        );
    }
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
