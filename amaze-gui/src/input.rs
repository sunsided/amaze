//! Panning and zooming the canvas with the mouse.

use eframe::egui;

use crate::*;

pub(crate) fn handle_panning_zooming(ctx: &egui::Context, app: &mut MyApp) {
    if ctx.input(|i| i.pointer.middle_down()) {
        if let Some(cursor_pos) = ctx.input(|i| i.pointer.latest_pos()) {
            if app.dragging {
                let delta = cursor_pos - app.last_cursor_pos;
                app.pan += delta;
            }
            app.dragging = true;
            app.last_cursor_pos = cursor_pos;
        }
    } else {
        app.dragging = false;
    }

    // Don't zoom with the scroll wheel while a popup/dropdown (e.g. a ComboBox)
    // is open, otherwise scrolling through combo options also zooms the view.
    let popup_open = egui::Popup::is_any_open(ctx);
    let scroll_delta = ctx.input(|i| i.smooth_scroll_delta.y);
    if scroll_delta != 0.0 && !popup_open {
        let zoom_factor = 1.1_f32.powf(scroll_delta / 10.0);
        app.zoom = (app.zoom * zoom_factor).clamp(0.1, 5.0);
    }
}
