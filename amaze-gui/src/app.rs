//! The eframe application: lays out the browser, the inspector and the canvas each frame.

use eframe::{App, Frame, egui};

use crate::state::Mode;
use crate::*;

impl App for MyApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut Frame) {
        let ctx = ui.ctx().clone();
        regenerate_when_due(self, ctx.input(|i| i.time));
        handle_panning_zooming(&ctx, self);
        tick_animation(self);

        let panel = egui::Frame::side_top_panel(ui.style()).inner_margin(12);
        egui::Panel::left("browser")
            .frame(panel)
            .default_size(240.0)
            .show_inside(ui, |ui| crate::panels::browser(self, ui));
        egui::Panel::right("inspector")
            .frame(panel)
            .default_size(280.0)
            .show_inside(ui, |ui| crate::panels::inspector(self, ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(ui.visuals().panel_fill))
            .show_inside(ui, |ui| canvas(self, ui, &ctx));

        ctx.request_repaint();
    }
}

/// Draws the current map with the renderer of its kind.
fn canvas(app: &mut MyApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    app.canvas = ui.max_rect();
    match app.mode {
        #[cfg(feature = "generators-hex")]
        Mode::Maze if app.choice.is_hex() => render_hex_maze(ui, app, ctx),
        Mode::Maze => render_maze(ui, app, ctx),
        Mode::Dungeon => render_dungeon(ui, app, ctx),
        Mode::City => render_city(ui, app),
    }
}
