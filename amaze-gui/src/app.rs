//! The eframe application: lays out the browser, the inspector and the canvas each frame.

use eframe::{App, Frame, egui};

use amaze::preamble::GetCoordinateBounds2D;

use crate::state::{Mode, Sheet};
use crate::{
    MyApp, hex_extent, icons, minimap, overlays, progress, regenerate_when_due, render_city,
    render_dungeon, render_hex_maze, render_maze,
};

impl App for MyApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut Frame) {
        let ctx = ui.ctx().clone();
        regenerate_when_due(self, ctx.input(|i| i.time));
        crate::timeline::tick(self, f64::from(ctx.input(|i| i.stable_dt).min(0.1)));
        crate::command::show(self, &ctx);

        let panel = side_panels(self, ui);
        if self.timeline.is_some() {
            egui::Panel::bottom("timeline")
                .frame(panel)
                .show(ui, |ui| crate::timeline::bar::bar(self, ui));
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(self.map_theme.palette().backdrop))
            .show(ui, |ui| {
                if self.compare.on {
                    crate::compare::show(self, ui);
                } else {
                    canvas(self, ui);
                }
            });

        publish_link(self, &ctx);
        ctx.request_repaint();
    }
}

/// Width below which the side panels become sheets, in points: a phone in portrait.
const NARROW: f32 = 720.0;

/// Draws the browser and the inspector: side by side the canvas on wide screens; on
/// narrow ones a top bar opens one of them at a time as a sheet over most of the width,
/// and picking a generator closes the browser again.
/// Returns the panels' frame, for the timeline bar.
fn side_panels(app: &mut MyApp, ui: &mut egui::Ui) -> egui::Frame {
    let panel = egui::Frame::side_top_panel(ui.style()).inner_margin(12);
    let width = ui.available_width();
    let narrow = width < NARROW;
    if narrow {
        egui::Panel::top("sheets")
            .frame(panel.inner_margin(8))
            .show(ui, |ui| sheet_bar(app, ui));
    } else {
        app.sheet = None;
    }

    let sheet = (width - 48.0).min(340.0);
    let open = app.sheet;
    let shown = |which: Sheet| !narrow || open == Some(which);
    if shown(Sheet::Browser) {
        let before = app.choice;
        let left = egui::Panel::left("browser").frame(panel);
        let left = if narrow {
            left.exact_size(sheet)
        } else {
            left.default_size(240.0)
        };
        left.show(ui, |ui| crate::panels::browser(app, ui));
        if narrow && app.choice != before {
            app.sheet = None;
        }
    }

    if shown(Sheet::Inspector) {
        let right = egui::Panel::right("inspector").frame(panel);
        let right = if narrow {
            right.exact_size(sheet)
        } else {
            right.default_size(280.0)
        };
        right.show(ui, |ui| crate::panels::inspector(app, ui));
    }

    panel
}

/// Draws the narrow-screen bar: the browser toggle, the generator's name and the
/// inspector toggle.
fn sheet_bar(app: &mut MyApp, ui: &mut egui::Ui) {
    let mut toggle = |ui: &mut egui::Ui, which: Sheet, text: String| {
        if ui
            .selectable_label(app.sheet == Some(which), text)
            .clicked()
        {
            app.sheet = (app.sheet != Some(which)).then_some(which);
        }
    };
    ui.horizontal(|ui| {
        toggle(ui, Sheet::Browser, format!("{} Generators", icons::LIST));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            toggle(
                ui,
                Sheet::Inspector,
                format!("{} Settings", icons::SLIDERS_HORIZONTAL),
            );
            ui.centered_and_justified(|ui| ui.strong(app.choice.name()));
        });
    });
}

/// Shows the current map's link in the address bar whenever it changes.
fn publish_link(app: &mut MyApp, ctx: &egui::Context) {
    if app.regenerate_at.is_some() {
        return;
    }

    let link = crate::link::encode(app, ctx.theme());
    if link != app.link {
        crate::link::publish(&link);
        app.link = link;
    }
}

/// Draws the current map with the renderer of its kind, under the camera, with the
/// minimap on top.
fn canvas(app: &mut MyApp, ui: &mut egui::Ui) {
    let (response, painter) =
        ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Unknown,
            true,
            "Map canvas: drag to pan, scroll or pinch to zoom, click to set start and goal",
        )
    });
    app.camera.update(ui, &response, extent(app));
    let painter = painter.with_clip_rect(response.rect);
    let thumbnail = match app.mode {
        #[cfg(feature = "generators-hex")]
        Mode::Maze if app.choice.is_hex() => {
            render_hex_maze(&painter, &response, app);
            None
        }
        Mode::Maze => render_maze(&painter, &response, app),
        Mode::Dungeon => Some(render_dungeon(&painter, &response, app)),
        Mode::City => Some(render_city(&painter, &response, app)),
    };

    overlays(ui, &painter, &response, app);
    progress(&painter, app);
    if let Some(thumbnail) = thumbnail {
        minimap(ui, &mut app.camera, thumbnail);
    }
}

/// Returns the size of the current map in world units.
fn extent(app: &MyApp) -> egui::Vec2 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "grid sizes are far below f32 precision"
    )]
    let tiles = |width: usize, height: usize| egui::vec2(width as f32, height as f32);
    match app.mode {
        #[cfg(feature = "generators-hex")]
        Mode::Maze if app.choice.is_hex() => app
            .hex_maze
            .lock()
            .unwrap()
            .as_ref()
            .map_or(egui::Vec2::ZERO, |m| hex_extent(m.width(), m.height())),
        Mode::Maze => {
            let maze = app.maze.lock().unwrap();
            tiles(maze.width(), maze.height())
        }
        Mode::Dungeon => {
            let dungeon = app.dungeon.lock().unwrap();
            tiles(dungeon.width(), dungeon.height())
        }
        Mode::City => tiles(app.city.width(), app.city.height()),
    }
}

/// Frame cost of the canvas, measured headless.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::generate_maze;
    use crate::state::AlgorithmChoice;
    use std::time::Instant;

    /// Builds an app showing a perfect `size × size` maze.
    fn app_with_maze(size: usize) -> MyApp {
        let app = MyApp::default();
        let maze = generate_maze(AlgorithmChoice::GrowingTree, 1, size, size);
        *app.maze.lock().unwrap() = maze;
        app
    }

    /// Runs `frames` frames of the whole UI and returns the mean CPU time per frame in
    /// milliseconds, including tessellation, and the vertices of the last frame, after
    /// zooming the canvas to `scale` points
    /// per cell, or leaving it fitted for `None`.
    fn mean_frame_ms(app: &mut MyApp, scale: Option<f32>, frames: u32) -> (f64, usize) {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0));
        let input = |events: Vec<egui::Event>| egui::RawInput {
            screen_rect: Some(screen),
            events,
            ..Default::default()
        };
        let run = |app: &mut MyApp, events: Vec<egui::Event>| {
            let output = ctx.run_ui(input(events), |ui| {
                app.ui(ui, &mut eframe::Frame::_new_kittest());
            });
            ctx.tessellate(output.shapes, output.pixels_per_point)
        };

        for _ in 0..3 {
            run(
                app,
                vec![egui::Event::PointerMoved(egui::pos2(600.0, 400.0))],
            );
        }

        let zoom = scale.map_or(0.0, |s| 400.0 * (s / app.camera.scale()).ln());
        for _ in 0..30 {
            run(
                app,
                vec![egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, zoom / 30.0),
                    modifiers: egui::Modifiers::NONE,
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                }],
            );
        }

        for _ in 0..60 {
            run(app, Vec::new());
        }

        let start = Instant::now();
        let mut vertices = 0;
        for _ in 0..frames {
            vertices = run(app, Vec::new())
                .iter()
                .map(|clipped| match &clipped.primitive {
                    egui::epaint::Primitive::Mesh(mesh) => mesh.vertices.len(),
                    egui::epaint::Primitive::Callback(_) | egui::epaint::Primitive::Clear(_) => 0,
                })
                .sum();
        }

        (
            start.elapsed().as_secs_f64() * 1e3 / f64::from(frames),
            vertices,
        )
    }

    /// Prints the frame time for 200² and 1000² mazes: fitted, at the densest mesh just
    /// above the texture threshold, and zoomed in close. Run with
    /// `cargo test --release -p amaze-gui frame_time -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement, not a check"]
    fn frame_time() {
        // The first dense frames pay for allocator growth; keep them out of the numbers.
        mean_frame_ms(&mut app_with_maze(200), Some(6.5), 60);
        for size in [200, 1000] {
            for scale in [None, Some(6.5), Some(40.0)] {
                let mut app = app_with_maze(size);
                let (ms, vertices) = mean_frame_ms(&mut app, scale, 60);
                let scale = app.camera.scale();
                let visible = app.camera.visible_world();
                println!(
                    "{size}x{size} at {scale:.1} pt per cell: {ms:.2} ms per frame, \
                     {vertices} vertices, {:.0}x{:.0} cells visible",
                    visible.width(),
                    visible.height()
                );
            }
        }
    }
}
