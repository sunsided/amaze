//! The canvas camera: maps world coordinates, in cells, to screen points, and turns
//! pointer input into smooth pans and zooms.
//!
//! - Dragging with the primary or middle button, or one finger, pans; releasing keeps the
//!   map gliding briefly.
//! - The wheel and pinch zoom towards the pointer, easing to the new scale.
//! - Until the user pans or zooms, the map stays fitted to the canvas, also when the
//!   canvas changes size.

use eframe::egui::{self, Pos2, Rect, Response, Vec2};

/// Screen points per cell at the closest zoom.
const MAX_SCALE: f32 = 96.0;

/// How far beyond the fitted view the user may zoom out, as a fraction of the fit scale.
const MIN_FIT_FRACTION: f32 = 0.5;

/// Margin around the fitted map, in points.
const FIT_PADDING: f32 = 24.0;

/// Rate at which the scale approaches its target, per second.
const ZOOM_EASING: f32 = 18.0;

/// Rate at which a released pan slows down, per second.
const GLIDE_DECAY: f32 = 6.0;

/// Glide speed below which the map stops, in points per second.
const GLIDE_STOP: f32 = 8.0;

/// Wheel points per e-fold of zoom.
const WHEEL_POINTS_PER_EFOLD: f32 = 400.0;

/// Where the canvas looks and how close.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Camera {
    /// Screen points per world unit, a cell side for square maps.
    scale: f32,
    /// The scale the camera eases towards.
    target_scale: f32,
    /// The screen point that stays put while the scale eases, usually the pointer.
    anchor: Option<Pos2>,
    /// Offset of the map's centre from the canvas centre, in points.
    pan: Vec2,
    /// Speed of the glide after a released drag, in points per second.
    velocity: Vec2,
    /// The canvas in the current frame.
    viewport: Rect,
    /// Size of the map in world units.
    extent: Vec2,
    /// Whether the next frame fits the map to the canvas.
    fit_pending: bool,
    /// Whether the view is still as the last fit left it; such a view refits when the
    /// canvas changes size.
    fitted: bool,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            scale: 1.0,
            target_scale: 1.0,
            anchor: None,
            pan: Vec2::ZERO,
            velocity: Vec2::ZERO,
            viewport: Rect::NOTHING,
            extent: Vec2::ZERO,
            fit_pending: true,
            fitted: true,
        }
    }
}

impl Camera {
    /// Fits the map to the canvas on the next frame.
    pub(crate) const fn fit(&mut self) {
        self.fit_pending = true;
    }

    /// Returns the screen points per world unit.
    pub(crate) const fn scale(&self) -> f32 {
        self.scale
    }

    /// Returns the size of the map in world units.
    pub(crate) const fn extent(&self) -> Vec2 {
        self.extent
    }

    /// Returns the canvas of the current frame.
    pub(crate) const fn viewport(&self) -> Rect {
        self.viewport
    }

    /// Returns the screen position of the world point `world`.
    pub(crate) fn to_screen(&self, world: Pos2) -> Pos2 {
        self.viewport.center() + self.pan + (world.to_vec2() - self.extent / 2.0) * self.scale
    }

    /// Returns the world point under the screen position `screen`.
    pub(crate) fn to_world(&self, screen: Pos2) -> Pos2 {
        (((screen - self.viewport.center() - self.pan) / self.scale) + self.extent / 2.0).to_pos2()
    }

    /// Returns the screen rectangle of the whole map.
    pub(crate) fn map_rect(&self) -> Rect {
        Rect::from_min_max(
            self.to_screen(Pos2::ZERO),
            self.to_screen(self.extent.to_pos2()),
        )
    }

    /// Returns the part of the world the canvas shows.
    pub(crate) fn visible_world(&self) -> Rect {
        Rect::from_min_max(
            self.to_world(self.viewport.min),
            self.to_world(self.viewport.max),
        )
    }

    /// Centres the view on the world point `world`, keeping the scale.
    pub(crate) fn centre_on(&mut self, world: Pos2) {
        self.pan = (self.extent / 2.0 - world.to_vec2()) * self.scale;
        self.velocity = Vec2::ZERO;
        self.fitted = false;
    }

    /// Advances the camera by one frame: takes the canvas and map size, fits when due, and
    /// applies drags, wheel and pinch on `response`.
    pub(crate) fn update(&mut self, ui: &egui::Ui, response: &Response, extent: Vec2) {
        let viewport = response.rect;
        let resized = viewport.size() != self.viewport.size();
        self.viewport = viewport;
        if extent != self.extent {
            self.extent = extent;
            self.fit_pending |= self.fitted;
        }

        if self.fit_pending || (self.fitted && resized) {
            self.apply_fit();
        }

        let dt = ui.input(|i| i.stable_dt).min(0.1);
        let calm = ui.style().animation_time <= 0.0;
        self.pan(ui, response, dt);
        if calm {
            self.velocity = Vec2::ZERO;
        }

        self.zoom(ui, response);
        self.ease(if calm { f32::INFINITY } else { dt });
    }

    /// Returns the scale at which the whole map fits the canvas, less padding.
    fn fit_scale(&self) -> f32 {
        if self.extent.x <= 0.0 || self.extent.y <= 0.0 {
            return 1.0;
        }

        let room = (self.viewport.size() - Vec2::splat(FIT_PADDING)).max(Vec2::splat(32.0));
        (room.x / self.extent.x).min(room.y / self.extent.y)
    }

    /// Returns the smallest scale the user may zoom out to.
    fn min_scale(&self) -> f32 {
        (self.fit_scale() * MIN_FIT_FRACTION).min(MAX_SCALE)
    }

    /// Fits and centres the map at once.
    fn apply_fit(&mut self) {
        self.scale = self.fit_scale().min(MAX_SCALE);
        self.target_scale = self.scale;
        self.anchor = None;
        self.pan = Vec2::ZERO;
        self.velocity = Vec2::ZERO;
        self.fit_pending = false;
        self.fitted = true;
    }

    /// Pans by the drag on `response`, or glides on after a released drag.
    fn pan(&mut self, ui: &egui::Ui, response: &Response, dt: f32) {
        let dragging = response.dragged_by(egui::PointerButton::Primary)
            || response.dragged_by(egui::PointerButton::Middle);
        if dragging {
            let delta = response.drag_delta();
            self.pan += delta;
            if dt > 0.0 {
                self.velocity = delta / dt;
            }

            if delta != Vec2::ZERO {
                self.fitted = false;
            }

            return;
        }

        if self.velocity.length() < GLIDE_STOP || ui.input(|i| i.pointer.any_down()) {
            self.velocity = Vec2::ZERO;
            return;
        }

        self.pan += self.velocity * dt;
        self.velocity *= (-GLIDE_DECAY * dt).exp();
    }

    /// Sets a new target scale from the wheel or a pinch over the canvas.
    fn zoom(&mut self, ui: &egui::Ui, response: &Response) {
        let Some(pointer) = response.hover_pos() else {
            return;
        };

        // Scrolling through an open dropdown must not zoom the map behind it.
        if egui::Popup::is_any_open(ui.ctx()) {
            return;
        }

        let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
        let factor = (scroll / WHEEL_POINTS_PER_EFOLD).exp() * pinch;
        if (factor - 1.0).abs() < f32::EPSILON {
            return;
        }

        self.target_scale = (self.target_scale * factor).clamp(self.min_scale(), MAX_SCALE);
        self.anchor = Some(pointer);
        self.fitted = false;
    }

    /// Moves the scale towards its target, keeping the world point under the anchor in
    /// place; an infinite `dt` jumps there at once, for reduced motion.
    fn ease(&mut self, dt: f32) {
        if (self.scale - self.target_scale).abs() <= self.target_scale * 1e-3 {
            self.scale = self.target_scale;
            return;
        }

        let anchor = self.anchor.unwrap_or_else(|| self.viewport.center());
        let world = self.to_world(anchor);
        let step = 1.0 - (-ZOOM_EASING * dt).exp();
        self.scale += (self.target_scale - self.scale) * step;
        self.pan += anchor - self.to_screen(world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a camera fitted to a `map` of world units on a `size` canvas.
    fn fitted(map: Vec2, size: Vec2) -> Camera {
        let mut camera = Camera {
            viewport: Rect::from_min_size(Pos2::ZERO, size),
            extent: map,
            ..Camera::default()
        };
        camera.apply_fit();
        camera
    }

    /// A fitted map is centred and fills the canvas less the padding on its tighter axis.
    #[test]
    fn fit_centres_and_fills() {
        let camera = fitted(Vec2::new(1000.0, 500.0), Vec2::new(724.0, 724.0));
        let map = camera.map_rect();

        assert!((map.width() - 700.0).abs() < 1e-3);
        assert!((map.center() - camera.viewport.center()).length() < 1e-3);
    }

    /// Screen and world coordinates convert back and forth.
    #[test]
    fn screen_and_world_round_trip() {
        let mut camera = fitted(Vec2::new(30.0, 20.0), Vec2::new(800.0, 600.0));
        camera.pan = Vec2::new(13.0, -7.0);
        let world = Pos2::new(4.5, 17.25);

        assert!((camera.to_world(camera.to_screen(world)) - world).length() < 1e-4);
    }

    /// Easing towards a new scale keeps the anchored world point under the anchor.
    #[test]
    fn easing_keeps_the_anchor_still() {
        let mut camera = fitted(Vec2::new(30.0, 20.0), Vec2::new(800.0, 600.0));
        let anchor = Pos2::new(250.0, 400.0);
        let world = camera.to_world(anchor);
        camera.target_scale = camera.scale * 3.0;
        camera.anchor = Some(anchor);
        for _ in 0..10 {
            camera.ease(1.0 / 60.0);
        }

        assert!((camera.to_screen(world) - anchor).length() < 1e-2);
    }

    /// Centring on a world point puts it in the middle of the canvas.
    #[test]
    fn centre_on_moves_the_point_to_the_middle() {
        let mut camera = fitted(Vec2::new(30.0, 20.0), Vec2::new(800.0, 600.0));
        camera.centre_on(Pos2::new(3.0, 4.0));

        assert!((camera.to_screen(Pos2::new(3.0, 4.0)) - camera.viewport.center()).length() < 1e-3);
    }
}
