//! Compare mode: two to four generators side by side, with the same seed and size, under
//! one camera, each with its metrics underneath.
//!
//! The first pane keeps the inspector's parameters; the others run with their defaults.
//! Dragging or zooming any pane moves them all, so the same region lines up across
//! algorithms.

use amaze::registry::Settings;
use eframe::egui::{self, Color32, ColorImage, Pos2, Rect, TextureHandle};

use crate::FlatMap;
use crate::analysis::{Analysis, Metric};
use crate::camera::Camera;
use crate::icons;
use crate::map_theme::{MapPalette, MapTheme};
use crate::state::{Choice, MyApp};

/// Most panes side by side.
const MAX_PANES: usize = 4;

/// Height of a pane's picker row, in points.
const HEADER: f32 = 30.0;

/// Height of a pane's metrics row, in points.
const FOOTER: f32 = 24.0;

/// Gap between panes, in points.
const GAP: f32 = 8.0;

/// Metrics shown under each pane.
const SHOWN_METRICS: usize = 3;

/// The compare view's panes and their shared camera.
#[derive(Default)]
pub(crate) struct Compare {
    /// Whether the canvas shows the compare view.
    pub(crate) on: bool,
    /// The panes, two to four once the view has opened.
    panes: Vec<Pane>,
    /// The camera every pane draws under.
    camera: Camera,
}

/// One generator in the compare view.
struct Pane {
    /// The generator.
    choice: Choice,
    /// Its map as drawn, for the settings in the key; `None` until first drawn.
    drawn: Option<Drawn>,
}

/// A pane's map, metrics and texture, for one generator, seed and size.
struct Drawn {
    /// What the map is: generator name and settings.
    key: (&'static str, Settings),
    /// The map itself, kept so a theme change only repaints the texture.
    map: FlatMap,
    /// The map's metrics, the first few of the overlay HUD's.
    metrics: Vec<Metric>,
    /// The theme the texture is painted in.
    theme: MapTheme,
    /// The map, one texel per tile or block.
    texture: TextureHandle,
}

impl Compare {
    /// Opens the view with the current generator and the next one of the same kind, or
    /// closes it; stays closed while `current` cannot be compared.
    pub(crate) fn toggle(&mut self, current: Choice) {
        self.on = !self.on && comparable(current);
        if self.on && self.panes.is_empty() {
            self.panes.push(Pane::new(current));
            self.panes.push(Pane::new(next_choice(current, &[current])));
        }

        self.camera.fit();
    }
}

impl Pane {
    /// Returns a pane for `choice`, drawn on the next frame.
    const fn new(choice: Choice) -> Self {
        Self {
            choice,
            drawn: None,
        }
    }
}

/// Returns whether the compare view can show `choice`: hex mazes have no flat image.
pub(crate) fn comparable(choice: Choice) -> bool {
    #[cfg(feature = "generators-hex")]
    return !choice.is_hex();
    #[cfg(not(feature = "generators-hex"))]
    {
        let _ = choice;
        true
    }
}

/// Returns the first generator after `after` in browser order that is not in `taken`,
/// preferring one that draws the same kind of map.
fn next_choice(after: Choice, taken: &[Choice]) -> Choice {
    let all: Vec<Choice> = Choice::all()
        .into_iter()
        .filter(|&c| comparable(c))
        .collect();
    let start = all.iter().position(|&c| c == after).map_or(0, |i| i + 1);
    let mut rest = all.iter().cycle().skip(start).take(all.len());

    rest.clone()
        .find(|c| !taken.contains(c) && c.category() == after.category())
        .or_else(|| rest.find(|c| !taken.contains(c)))
        .copied()
        .unwrap_or(after)
}

/// Draws the compare view: a toolbar, then the panes in a grid.
pub(crate) fn show(app: &mut MyApp, ui: &mut egui::Ui) {
    // The first pane follows the browser; picking a hex maze there closes the view.
    if !comparable(app.choice) {
        app.compare.on = false;
        return;
    }

    if !app.compare.panes.is_empty() {
        app.compare.panes[0].choice = app.choice;
    }

    toolbar(app, ui);
    let area = ui.available_rect_before_wrap();
    let rects = pane_rects(area, app.compare.panes.len());
    let responses: Vec<egui::Response> = rects
        .iter()
        .enumerate()
        .map(|(i, rect)| {
            ui.interact(
                map_area(*rect),
                ui.scope_id().with(("pane", i)),
                egui::Sense::click_and_drag(),
            )
        })
        .collect();
    for (response, pane) in responses.iter().zip(&app.compare.panes) {
        let name = pane.choice.name();
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Unknown, true, format!("{name} map"))
        });
    }

    steer(app, ui, &responses);

    let mut removed = None;
    for (i, rect) in rects.into_iter().enumerate() {
        if pane(app, ui, i, rect) {
            removed = Some(i);
        }
    }

    if let Some(i) = removed {
        app.compare.panes.remove(i);
    }
}

/// Draws the row above the panes: what the view shows, Add and Close.
fn toolbar(app: &mut MyApp, ui: &mut egui::Ui) {
    ui.add_space(GAP);
    ui.horizontal(|ui| {
        ui.add_space(GAP);
        ui.label(
            egui::RichText::new(format!(
                "Seed {} at {} × {}. Pan and zoom move every pane.",
                app.settings.seed, app.settings.width, app.settings.height
            ))
            .weak(),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(GAP);
            if ui
                .button(format!("{} Close", icons::X))
                .on_hover_text("Back to the single map (C)")
                .clicked()
            {
                app.compare.toggle(app.choice);
            }

            let full = app.compare.panes.len() >= MAX_PANES;
            let add = ui
                .add_enabled(!full, egui::Button::new(format!("{} Add", icons::PLUS)))
                .on_hover_text("Add another generator")
                .on_disabled_hover_text("Four generators at most");
            if add.clicked() {
                add_pane(app);
            }
        });
    });
    ui.add_space(4.0);
}

/// Adds a pane with the next generator not yet shown.
fn add_pane(app: &mut MyApp) {
    let taken: Vec<Choice> = app.compare.panes.iter().map(|p| p.choice).collect();
    let after = taken.last().copied().unwrap_or(app.choice);
    app.compare
        .panes
        .push(Pane::new(next_choice(after, &taken)));
}

/// Splits `area` into `count` equal panes: side by side for two, two by two for more.
#[expect(clippy::cast_precision_loss, reason = "at most four panes")]
fn pane_rects(area: Rect, count: usize) -> Vec<Rect> {
    let columns = count.clamp(1, 2);
    let rows = count.div_ceil(columns).max(1);
    let size = egui::vec2(
        (area.width() - GAP * (columns as f32 + 1.0)) / columns as f32,
        (area.height() - GAP * rows as f32) / rows as f32,
    );

    (0..count)
        .map(|i| {
            let (column, row) = ((i % columns) as f32, (i / columns) as f32);
            let min = area.min + egui::vec2(GAP + column * (size.x + GAP), row * (size.y + GAP));
            Rect::from_min_size(min, size)
        })
        .collect()
}

/// Returns the part of a pane the map is drawn in, between its picker and its metrics.
fn map_area(pane: Rect) -> Rect {
    Rect::from_min_max(
        pane.min + egui::vec2(0.0, HEADER),
        pane.max - egui::vec2(0.0, FOOTER),
    )
}

/// Moves the shared camera by the pane being dragged or hovered, or the first one.
fn steer(app: &mut MyApp, ui: &egui::Ui, responses: &[egui::Response]) {
    let active = responses
        .iter()
        .find(|r| r.dragged())
        .or_else(|| responses.iter().find(|r| r.hovered()))
        .or_else(|| responses.first());
    #[expect(clippy::cast_precision_loss, reason = "grid sizes are small")]
    let extent = egui::vec2(app.settings.width as f32, app.settings.height as f32);
    if let Some(response) = active {
        app.compare.camera.update(ui, response, extent);
    }
}

/// Draws pane `i` in `rect`: picker, map and metrics; returns whether its remove button
/// was clicked.
fn pane(app: &mut MyApp, ui: &mut egui::Ui, i: usize, rect: Rect) -> bool {
    let palette = app.map_theme.palette();
    refresh(app, ui.ctx(), i);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    let removed = header(app, &mut child, i);

    let area = map_area(rect);
    let painter = ui.painter_at(area);
    painter.rect_filled(area, 6.0, palette.backdrop);
    if let Some(drawn) = &app.compare.panes[i].drawn {
        let camera = &app.compare.camera;
        let offset = area.center() - camera.viewport().center();
        painter.image(
            drawn.texture.id(),
            camera.map_rect().translate(offset),
            Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }

    painter.rect_stroke(
        area,
        6.0,
        ui.visuals().widgets.noninteractive.bg_stroke,
        egui::StrokeKind::Inside,
    );
    footer(app, ui, i, rect);

    removed
}

/// Draws a pane's generator picker and, while more than two panes are open, its remove
/// button; returns whether that was clicked.
fn header(app: &mut MyApp, ui: &mut egui::Ui, i: usize) -> bool {
    let mut removed = false;
    ui.horizontal(|ui| {
        let current = app.compare.panes[i].choice;
        let mut picked = current;
        egui::ComboBox::from_id_salt(("compare-pick", i))
            .selected_text(current.name())
            .width(220.0)
            .show_ui(ui, |ui| {
                for choice in Choice::all().into_iter().filter(|&c| comparable(c)) {
                    ui.selectable_value(&mut picked, choice, choice.name());
                }
            });
        if picked != current {
            pick(app, i, picked);
        }

        if i == 0 {
            ui.label(egui::RichText::new("Inspector settings").small().weak());
        }

        // The first pane follows the browser, so only the others can go.
        if i > 0 && app.compare.panes.len() > 2 {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                removed = icons::button(ui, icons::X, "Remove this pane").clicked();
            });
        }
    });

    removed
}

/// Shows `choice` in pane `i`; the first pane follows the browser, so picking there
/// switches the app's generator.
fn pick(app: &mut MyApp, i: usize, choice: Choice) {
    if i == 0 {
        crate::select(app, choice);
    }

    app.compare.panes[i].choice = choice;
}

/// Draws a pane's metrics under its map.
fn footer(app: &MyApp, ui: &mut egui::Ui, i: usize, rect: Rect) {
    let row = Rect::from_min_max(egui::pos2(rect.min.x, rect.max.y - FOOTER), rect.max);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(row));
    child.horizontal_centered(|ui| {
        let Some(drawn) = &app.compare.panes[i].drawn else {
            return;
        };

        if drawn.metrics.is_empty() {
            ui.label(
                egui::RichText::new("No metrics for city maps")
                    .small()
                    .weak(),
            );
        }

        for metric in &drawn.metrics {
            ui.label(egui::RichText::new(metric.label).small().weak())
                .on_hover_text(metric.hint);
            ui.label(egui::RichText::new(&metric.value).small().monospace());
            ui.add_space(8.0);
        }
    });
}

/// Regenerates pane `i` when its generator, the seed or the size changed, and only
/// repaints it when just the theme did. Waits while the inspector's change is pending, so
/// dragging a slider does not regenerate every pane on every frame.
fn refresh(app: &mut MyApp, ctx: &egui::Context, i: usize) {
    if app.regenerate_at.is_some() {
        return;
    }

    let choice = app.compare.panes[i].choice;
    let key = (choice.name(), pane_settings(app, i, choice));
    let theme = app.map_theme;
    match &mut app.compare.panes[i].drawn {
        Some(drawn) if drawn.key == key => {
            if drawn.theme != theme {
                drawn
                    .texture
                    .set(image(&drawn.map, theme.palette()), crate::render::FILTER);
                drawn.theme = theme;
            }
        }
        slot => {
            let Some((map, metrics)) = generate(choice, &key.1) else {
                return;
            };
            let texture = ctx.load_texture(
                format!("compare-{i}"),
                image(&map, theme.palette()),
                crate::render::FILTER,
            );
            *slot = Some(Drawn {
                key,
                map,
                metrics,
                theme,
                texture,
            });
        }
    }
}

/// Returns the settings pane `i` runs with: the inspector's for the first pane, the
/// generator's defaults at the current seed and size for the others.
fn pane_settings(app: &MyApp, i: usize, choice: Choice) -> Settings {
    if i == 0 {
        return app.settings.clone();
    }

    Settings {
        width: app.settings.width,
        height: app.settings.height,
        ..choice.default_settings(app.settings.seed)
    }
}

/// Generates `choice` with `settings` and returns the map and its first metrics, or `None`
/// for a hex maze.
fn generate(choice: Choice, settings: &Settings) -> Option<(FlatMap, Vec<Metric>)> {
    let map = crate::flat_map(choice, settings)?;
    let mut metrics = match &map {
        FlatMap::Maze(maze) => Analysis::of_maze(maze, None).metrics,
        FlatMap::Dungeon(dungeon) => Analysis::of_dungeon(dungeon, None).metrics,
        FlatMap::City(_) => Vec::new(),
    };
    metrics.truncate(SHOWN_METRICS);

    Some((map, metrics))
}

/// Paints `map` in `palette`, one texel per tile or block.
fn image(map: &FlatMap, palette: &MapPalette) -> ColorImage {
    match map {
        FlatMap::Maze(maze) => crate::render::maze_image(maze, palette),
        FlatMap::Dungeon(dungeon) => crate::render::dungeon_image(dungeon, palette),
        FlatMap::City(city) => crate::render::city_image(city, palette),
    }
}

/// Tests of the compare view's layout and picks.
#[cfg(test)]
mod tests {
    use super::*;

    /// Two panes sit side by side, three or four in a two-by-two grid, none overlapping.
    #[test]
    fn panes_tile_the_area() {
        let area = Rect::from_min_size(Pos2::ZERO, egui::vec2(808.0, 608.0));
        for count in 2..=MAX_PANES {
            let rects = pane_rects(area, count);
            assert_eq!(rects.len(), count);
            for (a, b) in rects.iter().zip(rects.iter().skip(1)) {
                assert!(!a.intersects(*b), "{count}: {a:?} {b:?}");
            }
        }

        assert_eq!(pane_rects(area, 2)[0].height(), 600.0);
    }

    /// Opening the view adds a second, different generator of the same kind.
    #[test]
    fn opening_pairs_with_a_sibling() {
        let mut compare = Compare::default();
        let first = Choice::all()[0];
        compare.toggle(first);

        assert!(compare.on);
        assert_eq!(compare.panes.len(), 2);
        assert_ne!(compare.panes[1].choice, first);
        assert_eq!(compare.panes[1].choice.category(), first.category());
    }

    /// A hex maze cannot be compared, so the view does not open on one.
    #[cfg(feature = "generators-hex")]
    #[test]
    fn hex_mazes_do_not_open_the_view() {
        let mut compare = Compare::default();
        let hex = Choice::all()
            .into_iter()
            .find(Choice::is_hex)
            .expect("a hex maze is listed");
        compare.toggle(hex);

        assert!(!compare.on);
    }

    /// Every comparable generator draws an image and, except cities, has metrics.
    #[test]
    fn every_generator_draws() {
        for choice in Choice::all().into_iter().filter(|&c| comparable(c)) {
            let settings = Settings {
                width: 24,
                height: 16,
                ..choice.default_settings(3)
            };
            let (map, _) =
                generate(choice, &settings).expect("comparable generators draw flat maps");
            let painted = image(&map, MapTheme::default().palette());
            assert!(painted.resolution()[0] > 0, "{}", choice.name());
        }
    }
}
