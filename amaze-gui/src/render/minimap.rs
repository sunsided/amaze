//! The minimap: the whole map in a corner of the canvas, with the visible part outlined;
//! clicking or dragging on it moves the view there.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, TextureId, Vec2};

use crate::camera::Camera;
use crate::theme::Palette;

/// Largest side of the minimap, in points.
const SIDE: f32 = 180.0;

/// Gap between the minimap and the canvas corner, in points.
const MARGIN: f32 = 12.0;

/// A texture of the whole map and the world rectangle it covers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Thumbnail {
    /// The texture.
    pub(crate) texture: TextureId,
    /// The world rectangle the texture spans.
    pub(crate) world: Rect,
}

/// Draws the minimap of `thumbnail` in the canvas's lower-right corner while part of the
/// map is off screen, and centres the view where it is clicked or dragged.
pub(crate) fn minimap(ui: &egui::Ui, camera: &mut Camera, thumbnail: Thumbnail) {
    let viewport = camera.viewport();
    if viewport.contains_rect(camera.map_rect()) {
        return;
    }

    let world = thumbnail.world;
    let scale = SIDE / world.width().max(world.height());
    let rect = Rect::from_min_size(
        viewport.max - world.size() * scale - Vec2::splat(MARGIN),
        world.size() * scale,
    );
    let to_minimap = |p: Pos2| rect.min + (p - world.min) * scale;
    let to_world = |p: Pos2| world.min + (p - rect.min) / scale;

    let response = ui.interact(rect, ui.id().with("minimap"), egui::Sense::click_and_drag());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Other,
            true,
            "Minimap: click to move the view",
        )
    });
    if let Some(pointer) = response.interact_pointer_pos()
        && (response.clicked() || response.dragged())
    {
        camera.centre_on(to_world(pointer.clamp(rect.min, rect.max)));
    }

    let palette = Palette::of(ui.ctx().theme());
    let painter = ui.painter_at(viewport);
    painter.rect_filled(rect.expand(4.0), 6.0, palette.sheet);
    painter.image(
        thumbnail.texture,
        rect,
        Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );

    let seen = camera.visible_world();
    let outline = Rect::from_min_max(to_minimap(seen.min), to_minimap(seen.max)).intersect(rect);
    painter.rect_stroke(
        outline,
        0.0,
        Stroke::new(2.0_f32, palette.highlighter),
        egui::StrokeKind::Middle,
    );
    painter.rect_stroke(
        rect.expand(4.0),
        6.0,
        Stroke::new(1.0_f32, palette.ink.gamma_multiply(0.12)),
        egui::StrokeKind::Inside,
    );
}
