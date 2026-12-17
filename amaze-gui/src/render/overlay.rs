//! Analysis overlays on the canvas: a distance heatmap, the longest path, dead ends and
//! chokepoints, a metrics HUD and a tooltip with the hovered cell's distance and exits.
//!
//! Square mazes and dungeons draw the cell layers as one texture with a texel per cell;
//! hex mazes draw the visible hexes as one mesh. The analysis is cached per map version
//! and distance source, the texture per everything it shows.

use std::hash::{DefaultHasher, Hash, Hasher};

use amaze::preamble::GetCoordinateBounds2D;
use eframe::egui::{self, Color32, ColorImage, Pos2, Response};

use super::{MapTexture, cell_at};
use crate::analysis::Analysis;
use crate::state::{Mode, MyApp};
use crate::theme::Palette;

/// Which overlays are on, and how strongly the heatmap shows.
#[derive(Debug, Clone, Copy, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is an independent checkbox; any combination is valid"
)]
pub(crate) struct Overlays {
    /// Colour each cell by its distance from the start, or from one end of the longest
    /// path when no start is picked.
    pub(crate) distance: bool,
    /// Draw the longest path between the two cells farthest apart.
    pub(crate) solution: bool,
    /// Mark the cells with exactly one way on.
    pub(crate) dead_ends: bool,
    /// Mark the cells whose removal splits the map.
    pub(crate) chokepoints: bool,
    /// Show the metrics HUD in the canvas corner.
    pub(crate) hud: bool,
    /// Opacity of the heatmap, `0..=1`.
    pub(crate) opacity: f32,
}

impl Default for Overlays {
    fn default() -> Self {
        Self {
            distance: false,
            solution: false,
            dead_ends: false,
            chokepoints: false,
            hud: false,
            opacity: 0.7,
        }
    }
}

impl Overlays {
    /// Returns whether any overlay is on.
    pub(crate) const fn any(self) -> bool {
        self.distance || self.solution || self.dead_ends || self.chokepoints || self.hud
    }

    /// Returns whether any overlay colours cells.
    const fn colours_cells(self) -> bool {
        self.distance || self.dead_ends
    }
}

/// The analysis of the current map and the key it was computed for.
#[derive(Default)]
pub(crate) struct AnalysisCache {
    /// Map version and distance source of the cached analysis, and the analysis.
    cached: Option<((u64, Option<usize>), Analysis)>,
    /// The cell layers of square maps as a texture.
    texture: MapTexture,
}

/// Stops of the distance ramp, near to far: perceptually even and readable in both
/// themes and with red-green colour blindness.
const RAMP: [Color32; 5] = [
    Color32::from_rgb(0x44, 0x01, 0x54),
    Color32::from_rgb(0x3B, 0x52, 0x8B),
    Color32::from_rgb(0x21, 0x91, 0x8C),
    Color32::from_rgb(0x5E, 0xC9, 0x62),
    Color32::from_rgb(0xFD, 0xE7, 0x25),
];

/// Fill of the dead ends: orange from a colour-blind-safe set, apart from the ramp.
const DEAD_END: Color32 = Color32::from_rgb(0xFE, 0x61, 0x00);

/// Dots on the chokepoints: magenta from the same set.
const GATE: Color32 = Color32::from_rgb(0xDC, 0x26, 0x7F);

/// Draws the overlays that are on, unless the map is a city or a replay is running.
pub(crate) fn overlays(
    ui: &egui::Ui,
    painter: &egui::Painter,
    response: &Response,
    app: &mut MyApp,
) {
    let on = app.overlays;
    if !on.any() || app.timeline.is_some() || app.mode == Mode::City {
        return;
    }

    let Some(analysis) = analysis(app) else {
        return;
    };

    let palette = Palette::of(ui.ctx().theme());
    if on.colours_cells() {
        draw_cells(painter, app, &analysis, palette);
    }

    if on.solution {
        draw_solution(painter, app, &analysis, palette);
    }

    if on.chokepoints && !analysis.perfect {
        draw_gates(painter, app, &analysis);
    }

    if let Some(cell) = response
        .hover_pos()
        .and_then(|p| hovered(app, &analysis, p))
    {
        cell_tooltip(response, &analysis, cell);
    }

    if on.hud {
        hud(ui, response.rect, &analysis);
    }

    app.analysis.cached = Some(((app.map_version, source(app, analysis.width)), analysis));
}

/// Returns the analysis of the current map, from the cache when the map and source have
/// not changed. The caller puts it back.
fn analysis(app: &mut MyApp) -> Option<Analysis> {
    let width = map_width(app)?;
    let key = (app.map_version, source(app, width));
    if let Some((cached, analysis)) = app.analysis.cached.take()
        && cached == key
    {
        return Some(analysis);
    }

    Some(match app.mode {
        #[cfg(feature = "generators-hex")]
        Mode::Maze if app.choice.is_hex() => {
            Analysis::of_hex_maze(app.hex_maze.lock().unwrap().as_ref()?, key.1)
        }
        Mode::Maze => Analysis::of_maze(&app.maze.lock().unwrap(), key.1),
        Mode::Dungeon => Analysis::of_dungeon(&app.dungeon.lock().unwrap(), key.1),
        Mode::City => return None,
    })
}

/// Returns the width of the current map in cells.
fn map_width(app: &MyApp) -> Option<usize> {
    Some(match app.mode {
        #[cfg(feature = "generators-hex")]
        Mode::Maze if app.choice.is_hex() => app.hex_maze.lock().unwrap().as_ref()?.width(),
        Mode::Maze => app.maze.lock().unwrap().width(),
        Mode::Dungeon => app.dungeon.lock().unwrap().width(),
        Mode::City => return None,
    })
}

/// Returns the index of the picked start cell, the source of the distances.
fn source(app: &MyApp, width: usize) -> Option<usize> {
    #[cfg(feature = "generators-hex")]
    if app.choice.is_hex() {
        let hex = app.hex_start_cell?;
        return Some(usize::try_from(hex.r).ok()? * width + usize::try_from(hex.q).ok()?);
    }

    app.start_cell.map(|c| c.y * width + c.x)
}

/// Returns the overlay colour of `cell`: its distance on the ramp, or the dead-end mark.
fn colour(on: Overlays, analysis: &Analysis, cell: usize) -> Color32 {
    if on.dead_ends && analysis.dead_ends[cell] {
        return DEAD_END;
    }

    match analysis.distance[cell] {
        Some(d) if on.distance => {
            #[expect(clippy::cast_precision_loss, reason = "distances are small")]
            let t = d as f32 / analysis.farthest as f32;
            ramp(t).gamma_multiply(on.opacity)
        }
        _ => Color32::TRANSPARENT,
    }
}

/// Returns the ramp colour at `t` in `0..=1`.
fn ramp(t: f32) -> Color32 {
    #[expect(clippy::cast_precision_loss, reason = "five stops")]
    let scaled = t.clamp(0.0, 1.0) * (RAMP.len() - 1) as f32;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to the stops"
    )]
    let low = (scaled.floor() as usize).min(RAMP.len() - 2);

    #[expect(clippy::cast_precision_loss, reason = "five stops")]
    RAMP[low].lerp_to_gamma(RAMP[low + 1], scaled - low as f32)
}

/// Draws the cell layers: a texture over a square map, a mesh of the visible hexes.
fn draw_cells(painter: &egui::Painter, app: &mut MyApp, analysis: &Analysis, palette: Palette) {
    let on = app.overlays;
    let cells = analysis.distance.len();
    let height = cells / analysis.width.max(1);
    #[cfg(feature = "generators-hex")]
    if app.choice.is_hex() && app.mode == Mode::Maze {
        let mut mesh = egui::Mesh::default();
        super::hex::for_visible(&app.camera, analysis.width, height, |q, r, cell| {
            let colour = colour(on, analysis, cell);
            if colour != Color32::TRANSPARENT {
                super::hex::add_cell(&mut mesh, &app.camera, q, r, colour);
            }
        });
        painter.add(mesh);
        return;
    }

    let mut hasher = DefaultHasher::new();
    (app.map_version, source(app, analysis.width)).hash(&mut hasher);
    (
        on.distance,
        on.dead_ends,
        on.chokepoints,
        on.opacity.to_bits(),
    )
        .hash(&mut hasher);
    palette.highlighter.hash(&mut hasher);
    let texture = app
        .analysis
        .texture
        .get(painter.ctx(), hasher.finish(), || {
            let mut image = ColorImage::filled([analysis.width, height], Color32::TRANSPARENT);
            for (cell, pixel) in image.pixels_mut().iter_mut().enumerate() {
                *pixel = colour(on, analysis, cell);
            }

            image
        });
    #[expect(clippy::cast_precision_loss, reason = "grid sizes are small")]
    let far = Pos2::new(analysis.width as f32, height as f32);
    painter.image(
        texture.id(),
        egui::Rect::from_min_max(app.camera.to_screen(Pos2::ZERO), app.camera.to_screen(far)),
        egui::Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
}

/// Draws the longest path as a line through the cell centres, with dots at both ends.
fn draw_solution(painter: &egui::Painter, app: &MyApp, analysis: &Analysis, palette: Palette) {
    let points: Vec<Pos2> = analysis
        .solution
        .iter()
        .map(|&cell| app.camera.to_screen(centre(app, analysis.width, cell)))
        .collect();
    let width = (app.camera.scale() * 0.22).clamp(1.5, 5.0);
    // A dark casing keeps the line readable over the far, yellow end of the heatmap.
    painter.add(egui::Shape::line(
        points.clone(),
        egui::Stroke::new(width + 2.0, Color32::from_black_alpha(160)),
    ));
    painter.add(egui::Shape::line(
        points.clone(),
        egui::Stroke::new(width, palette.highlighter),
    ));
    for end in [points.first(), points.last()].into_iter().flatten() {
        painter.circle_filled(*end, width * 1.6, palette.highlighter);
    }
}

/// Draws a dot on every visible chokepoint worth marking.
fn draw_gates(painter: &egui::Painter, app: &MyApp, analysis: &Analysis) {
    let radius = (app.camera.scale() * 0.28).max(1.5);
    let height = analysis.distance.len() / analysis.width.max(1);
    let dot = |cell: usize| {
        if analysis.gates[cell] {
            let at = app.camera.to_screen(centre(app, analysis.width, cell));
            painter.circle(at, radius, GATE, egui::Stroke::new(1.0_f32, Color32::WHITE));
        }
    };
    #[cfg(feature = "generators-hex")]
    if app.choice.is_hex() && app.mode == Mode::Maze {
        super::hex::for_visible(&app.camera, analysis.width, height, |_, _, cell| dot(cell));
        return;
    }

    let (columns, rows) = super::visible_cells(&app.camera, analysis.width, height);
    for y in rows {
        for x in columns.clone() {
            dot(y * analysis.width + x);
        }
    }
}

/// Returns the world position of the centre of `cell`.
#[cfg_attr(
    not(feature = "generators-hex"),
    expect(unused_variables, reason = "only hex maps need the app")
)]
fn centre(app: &MyApp, width: usize, cell: usize) -> Pos2 {
    let (x, y) = (cell % width, cell / width);
    #[cfg(feature = "generators-hex")]
    if app.choice.is_hex() {
        return super::hex::centre_of(x, y);
    }

    #[expect(clippy::cast_precision_loss, reason = "grid sizes are small")]
    Pos2::new(x as f32 + 0.5, y as f32 + 0.5)
}

/// Returns the index of the cell under the screen point `pointer`.
fn hovered(app: &MyApp, analysis: &Analysis, pointer: Pos2) -> Option<usize> {
    let width = analysis.width;
    let height = analysis.distance.len() / width.max(1);
    #[cfg(feature = "generators-hex")]
    if app.choice.is_hex() {
        let hex = super::hex::hex_at(app.camera.to_world(pointer), width, height)?;
        return Some(usize::try_from(hex.r).ok()? * width + usize::try_from(hex.q).ok()?);
    }

    cell_at(&app.camera, pointer, width, height).map(|(x, y)| y * width + x)
}

/// Shows the hovered cell's distance and number of exits next to the pointer.
fn cell_tooltip(response: &Response, analysis: &Analysis, cell: usize) {
    if analysis.degree[cell] == 0 {
        return;
    }

    let distance =
        analysis.distance[cell].map_or_else(|| "unreachable".to_owned(), |d| format!("{d} steps"));
    let exits = analysis.degree[cell];
    let mut lines = vec![format!("Distance: {distance}"), format!("Exits: {exits}")];
    if analysis.dead_ends[cell] {
        lines.push("Dead end".to_owned());
    } else if analysis.chokepoints[cell] && !analysis.perfect {
        lines.push("Chokepoint".to_owned());
    }

    response.clone().on_hover_text_at_pointer(lines.join("\n"));
}

/// Draws the metrics HUD in the upper-left corner of the canvas.
fn hud(ui: &egui::Ui, canvas: egui::Rect, analysis: &Analysis) {
    egui::Area::new(egui::Id::unique("metrics-hud"))
        .fixed_pos(canvas.left_top() + egui::vec2(12.0, 12.0))
        .order(egui::Order::Foreground)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                egui::Grid::new("metrics")
                    .num_columns(2)
                    .spacing([16.0, 4.0])
                    .show(ui, |ui| {
                        for metric in &analysis.metrics {
                            ui.label(egui::RichText::new(metric.label).weak())
                                .on_hover_text(metric.hint);
                            ui.label(egui::RichText::new(&metric.value).monospace());
                            ui.end_row();
                        }
                    });
            });
        });
}
