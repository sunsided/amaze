//! The eframe application: lays out the panels and the canvas each frame.

use eframe::{App, Frame, egui};

use crate::*;

impl App for MyApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut Frame) {
        let ctx = ui.ctx().clone();

        handle_panning_zooming(&ctx, self);
        tick_animation(self);

        let panel = egui::Frame::side_top_panel(ui.style()).inner_margin(12);
        egui::Panel::left("controls_panel")
            .frame(panel)
            .show_inside(ui, |ui| {
                crate::panels::controls(self, ui);
            });

        egui::CentralPanel::default().show_inside(ui, |ui| {
            ui.heading(match self.mode {
                Mode::Maze => "Maze Renderer",
                Mode::Dungeon => "Dungeon Renderer",
            });
            ui.separator();

            if self.mode == Mode::Maze {
                #[cfg(feature = "generators-hex")]
                if self.algorithm.is_hex() {
                    render_hex_maze(ui, self, &ctx);
                } else {
                    render_maze(ui, self, &ctx);
                }
                #[cfg(not(feature = "generators-hex"))]
                render_maze(ui, self, &ctx);
            } else {
                render_dungeon(ui, self, &ctx);
            }
        });

        ctx.request_repaint();
    }
}
