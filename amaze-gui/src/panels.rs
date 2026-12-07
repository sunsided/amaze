//! The side panels: the generator browser on the left and the inspector on the right.

use amaze::registry::{Category, Param, ParamKind, Value};
use eframe::egui;
use rand::RngExt;

use crate::icons;
use crate::link::{MAX_SIZE, MIN_SIZE};
use crate::map_theme::{MapPalette, MapTheme};
use crate::state::{Choice, Mode, MyApp};
use crate::theme::TITLE;

/// Draws the generator browser: a search field and the generators grouped by kind.
pub(crate) fn browser(app: &mut MyApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.heading("Generators");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            theme_switch(ui);
            source_link(ui);
        });
    });
    ui.add(
        egui::TextEdit::singleline(&mut app.search)
            .hint_text(format!("{} Search", icons::MAGNIFYING_GLASS))
            .desired_width(f32::INFINITY),
    );
    ui.add_space(8.0);

    let needle = app.search.to_lowercase();
    let choices: Vec<Choice> = Choice::all()
        .into_iter()
        .filter(|c| needle.is_empty() || c.name().to_lowercase().contains(&needle))
        .collect();
    egui::ScrollArea::vertical().show(ui, |ui| {
        for (category, icon, title) in [
            (Category::Maze, icons::GRID_FOUR, "Mazes"),
            (Category::Dungeon, icons::MAP_TRIFOLD, "Dungeons and caves"),
            (Category::City, icons::BUILDINGS, "Cities"),
        ] {
            let group: Vec<Choice> = choices
                .iter()
                .copied()
                .filter(|c| c.category() == category)
                .collect();
            if !group.is_empty() {
                group_list(app, ui, &format!("{icon} {title}"), group);
            }
        }
    });
    app.reveal_choice = false;
}

/// Draws one collapsible group of the browser.
fn group_list(app: &mut MyApp, ui: &mut egui::Ui, title: &str, group: Vec<Choice>) {
    egui::CollapsingHeader::new(title)
        .default_open(true)
        .show(ui, |ui| {
            for choice in group {
                let selected = choice == app.choice;
                let response = ui
                    .selectable_label(selected, choice.name())
                    .on_hover_text(choice.description());
                if selected && app.reveal_choice {
                    response.scroll_to_me(Some(egui::Align::Center));
                }

                if response.clicked() && !selected {
                    crate::select(app, choice);
                }
            }
        });
}

/// Draws the inspector: the generator's name and explainer, then size, seed and
/// parameters. Every change regenerates after a short pause.
pub(crate) fn inspector(app: &mut MyApp, ui: &mut egui::Ui) {
    let now = ui.input(|i| i.time);
    ui.label(
        egui::RichText::new(app.choice.name()).text_style(egui::TextStyle::Name(TITLE.into())),
    );
    explainer(app.choice, ui);
    ui.add_space(12.0);

    egui::ScrollArea::vertical().show(ui, |ui| {
        let mut changed = size_and_seed(app, ui);
        changed |= parameters(app, ui);
        if changed {
            crate::schedule(app, now);
        }

        map_themes(app, ui);
        if app.mode != Mode::City {
            overlay_toggles(app, ui);
        }

        ui.add_space(12.0);
        actions(app, ui);
        ui.add_space(12.0);
        if let Some((notice, until)) = &app.notice
            && now < *until
        {
            ui.add_space(8.0);
            ui.label(egui::RichText::new(notice).small());
        }

        let hint = if app.mode == Mode::City {
            "Drag to pan, scroll or pinch to zoom. Ctrl+K finds anything; ? lists the shortcuts."
        } else {
            "Drag to pan, scroll or pinch to zoom, click cells to set start and goal. Ctrl+K finds anything; ? lists the shortcuts."
        };
        ui.label(egui::RichText::new(hint).small().weak());
    });
}

/// Draws the explainer card: what the generator does, on a raised sheet.
fn explainer(choice: Choice, ui: &mut egui::Ui) {
    let visuals = ui.visuals();
    egui::Frame::new()
        .fill(visuals.window_fill)
        .stroke(visuals.window_stroke)
        .corner_radius(6)
        .inner_margin(12)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(choice.description());
        });
}

/// Draws the width, height and seed fields; returns whether one changed.
fn size_and_seed(app: &mut MyApp, ui: &mut egui::Ui) -> bool {
    let mut changed = false;
    egui::Grid::new("size_and_seed")
        .num_columns(2)
        .spacing([8.0, 8.0])
        .show(ui, |ui| {
            ui.label("Width");
            changed |= ui
                .add(egui::DragValue::new(&mut app.settings.width).range(MIN_SIZE..=MAX_SIZE))
                .changed();
            ui.end_row();

            ui.label("Height");
            changed |= ui
                .add(egui::DragValue::new(&mut app.settings.height).range(MIN_SIZE..=MAX_SIZE))
                .changed();
            ui.end_row();

            ui.label("Seed");
            changed |= ui.horizontal(|ui| seed_field(app, ui)).inner;
            ui.end_row();
        });

    changed
}

/// Draws the seed field and the dice that rolls a new seed; returns whether the seed
/// changed.
fn seed_field(app: &mut MyApp, ui: &mut egui::Ui) -> bool {
    let field = ui.add(
        egui::TextEdit::singleline(&mut app.seed_input)
            .font(egui::TextStyle::Monospace)
            .desired_width(110.0),
    );
    if field.changed()
        && let Ok(seed) = app.seed_input.trim().parse::<u64>()
    {
        app.settings.seed = seed;
        return true;
    }

    let rolled = icons::button(ui, icons::DICE_FIVE, "Roll a new seed (N)").clicked();
    if rolled {
        set_random_seed(app);
    }

    rolled
}

/// Picks a random seed and shows it in the seed field.
fn set_random_seed(app: &mut MyApp) {
    app.settings.seed = rand::rng().random_range(0..1_000_000u64);
    app.seed_input = app.settings.seed.to_string();
}

/// Rolls a new seed and regenerates at once.
pub(crate) fn roll_seed(app: &mut MyApp) {
    set_random_seed(app);
    crate::regenerate(app);
}

/// Draws the generator's parameters and a reset button; returns whether a value changed.
fn parameters(app: &mut MyApp, ui: &mut egui::Ui) -> bool {
    let params = app.choice.params();
    if params.is_empty() {
        return false;
    }

    ui.add_space(12.0);
    ui.heading("Parameters");
    let mut changed = false;
    for (param, value) in params.iter().zip(app.settings.values.iter_mut()) {
        changed |= param_widget(ui, param, value);
    }

    let reset = ui
        .button(format!("{} Defaults", icons::ARROW_COUNTER_CLOCKWISE))
        .on_hover_text("Reset every parameter to its default")
        .clicked();
    if reset {
        app.settings.values = params.iter().map(|p| p.default).collect();
    }

    changed || reset
}

/// Draws the widget for one parameter; returns whether its value changed.
fn param_widget(ui: &mut egui::Ui, param: &Param, value: &mut Value) -> bool {
    match (param.kind, value) {
        (ParamKind::Int { min, max }, Value::Int(v)) => ui
            .add(egui::Slider::new(v, min..=max).text(param.name))
            .changed(),
        (ParamKind::Float { min, max }, Value::Float(v)) => ui
            .add(egui::Slider::new(v, min..=max).text(param.name))
            .changed(),
        (ParamKind::Bool, Value::Bool(v)) => ui.checkbox(v, param.name).changed(),
        (ParamKind::Choice(options), Value::Choice(v)) => {
            let before = *v;
            egui::ComboBox::from_label(param.name)
                .selected_text(options.get(*v).copied().unwrap_or("?"))
                .show_index(ui, v, options.len(), |i| options[i]);
            *v != before
        }
        _ => false,
    }
}

/// Draws the map theme switcher: a swatch per theme, previewing its backdrop, cells and
/// walls.
fn map_themes(app: &mut MyApp, ui: &mut egui::Ui) {
    ui.add_space(12.0);
    ui.heading("Map theme");
    let chrome = crate::theme::Palette::of(ui.ctx().theme());
    ui.horizontal_wrapped(|ui| {
        for theme in MapTheme::ALL {
            let (rect, response) =
                ui.allocate_exact_size(egui::vec2(44.0, 32.0), egui::Sense::click());
            swatch(ui.painter(), rect, theme.palette());
            let selected = theme == app.map_theme;
            let ring = if selected {
                Some(egui::Stroke::new(2.0_f32, chrome.highlighter))
            } else {
                (response.hovered() || response.has_focus())
                    .then(|| egui::Stroke::new(1.0_f32, chrome.ink_faint))
            };
            if let Some(ring) = ring {
                ui.painter()
                    .rect_stroke(rect.expand(2.0), 4.0, ring, egui::StrokeKind::Outside);
            }

            let response = response.on_hover_text(theme.name());
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::RadioButton,
                    true,
                    selected,
                    theme.name(),
                )
            });
            if response.clicked() && !selected {
                app.map_theme = theme;
            }
        }
    });
    ui.label(egui::RichText::new(app.map_theme.name()).small().weak());
}

/// Paints a preview of a map theme into `rect`: the backdrop, a two-by-two checker of
/// cells and an L of wall, with the theme's glow.
fn swatch(painter: &egui::Painter, rect: egui::Rect, palette: &MapPalette) {
    painter.rect_filled(rect, 4.0, palette.backdrop);
    let inner = rect.shrink(6.0);
    let half = inner.size() / 2.0;
    for (i, offset) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]
        .into_iter()
        .enumerate()
    {
        let min = inner.min + egui::vec2(offset.0 * half.x, offset.1 * half.y);
        painter.rect_filled(
            egui::Rect::from_min_size(min, half),
            0.0,
            palette.cells[i % 2],
        );
    }

    let wall = [
        egui::pos2(inner.center().x, inner.top()),
        inner.center(),
        egui::pos2(inner.right(), inner.center().y),
    ];
    if let Some(glow) = palette.glow {
        painter.line(wall.to_vec(), egui::Stroke::new(6.0_f32, glow));
    }

    painter.line(wall.to_vec(), egui::Stroke::new(2.0_f32, palette.wall));
    painter.rect_stroke(
        inner,
        0.0,
        egui::Stroke::new(2.0_f32, palette.wall),
        egui::StrokeKind::Middle,
    );
}

/// Draws the overlay switches and the heatmap opacity.
fn overlay_toggles(app: &mut MyApp, ui: &mut egui::Ui) {
    ui.add_space(12.0);
    ui.heading("Overlays");
    let on = &mut app.overlays;
    ui.checkbox(&mut on.distance, "Distance")
        .on_hover_text("Colour cells by steps from the start, or from one end of the longest path");
    ui.add_enabled(
        on.distance,
        egui::Slider::new(&mut on.opacity, 0.1..=1.0)
            .text("Opacity")
            .show_value(false),
    );

    ui.checkbox(&mut on.solution, "Longest path")
        .on_hover_text("The path between the two cells farthest apart");
    ui.checkbox(&mut on.dead_ends, "Dead ends")
        .on_hover_text("Cells with exactly one way on");
    ui.checkbox(&mut on.chokepoints, "Chokepoints")
        .on_hover_text("Cells whose removal splits the map; in a perfect maze, every junction");
    ui.checkbox(&mut on.hud, "Metrics")
        .on_hover_text("Measures of the map in the corner of the canvas");
    if app.timeline.is_some() && on.any() {
        ui.label(
            egui::RichText::new("Hidden while the timeline is open.")
                .small()
                .weak(),
        );
    }
}

/// Draws the animation and view buttons.
fn actions(app: &mut MyApp, ui: &mut egui::Ui) {
    ui.horizontal_wrapped(|ui| {
        if ui
            .button(format!("{} Animate", icons::PLAY))
            .on_hover_text("Replay how the map was built, step by step")
            .clicked()
        {
            crate::timeline::start(app);
        }

        export_menu(app, ui);

        if ui
            .add_enabled(
                crate::compare::comparable(app.choice),
                egui::Button::selectable(app.compare.on, format!("{} Compare", icons::COLUMNS)),
            )
            .on_hover_text("Show generators side by side with the same seed and size (C)")
            .on_disabled_hover_text("Hex mazes cannot be compared yet")
            .clicked()
        {
            app.compare.toggle(app.choice);
        }

        if ui
            .button(format!("{} Copy link", icons::LINK))
            .on_hover_text("Copy a link that opens this map with these settings")
            .clicked()
        {
            let link = crate::link::encode(app, ui.ctx().theme());
            ui.ctx().copy_text(crate::link::url(&link));
        }

        if ui
            .button(format!("{} Fit view", icons::CORNERS_OUT))
            .on_hover_text("Fit the map to the canvas and clear start and goal")
            .clicked()
        {
            fit_view(app);
        }
    });
}

/// Draws the Export menu, one entry per format, and the result of the last export.
fn export_menu(app: &mut MyApp, ui: &mut egui::Ui) {
    let response = ui.menu_button(format!("{} Export", icons::DOWNLOAD), |ui| {
        for format in crate::export::Format::ALL {
            let reason = format.unavailable(app);
            let item = ui
                .add_enabled(reason.is_none(), egui::Button::new(format.label()))
                .on_hover_text(format.hint())
                .on_disabled_hover_text(reason.unwrap_or_default());
            if item.clicked() {
                let now = ui.input(|i| i.time);
                app.notice = Some((
                    crate::export::export(app, format, ui.ctx().theme()),
                    now + 4.0,
                ));
                ui.close();
            }
        }
    });
    response
        .response
        .on_hover_text("Save the map as an image, drawing or data");
}

/// Fits the map to the canvas on the next frame and clears the picked cells.
pub(crate) fn fit_view(app: &mut MyApp) {
    app.camera.fit();
    app.start_cell = None;
    app.end_cell = None;
    #[cfg(feature = "generators-hex")]
    {
        app.hex_start_cell = None;
        app.hex_end_cell = None;
    }
}

/// Address of the source repository, which the demo links back to.
const REPOSITORY: &str = "https://github.com/sunsided/amaze";

/// Draws a button that opens the source repository in a new tab.
fn source_link(ui: &mut egui::Ui) {
    if icons::button(ui, icons::GITHUB_LOGO, "Source code on GitHub").clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(REPOSITORY));
    }
}

/// Draws the light and dark mode switch: a sun in dark mode, a moon in light mode.
fn theme_switch(ui: &mut egui::Ui) {
    let dark = ui.ctx().theme() == egui::Theme::Dark;
    let (icon, hint, next) = if dark {
        (icons::SUN, "Switch to light mode", egui::Theme::Light)
    } else {
        (icons::MOON, "Switch to dark mode", egui::Theme::Dark)
    };
    if icons::button(ui, icon, hint).clicked() {
        ui.ctx().set_theme(next);
    }
}
