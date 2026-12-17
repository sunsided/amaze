//! The command palette, the keyboard shortcuts and the shortcut sheet.
//!
//! Ctrl+K (Cmd+K on macOS) opens a palette that finds any generator, map theme or action
//! by fuzzy matching; arrows pick, Enter runs, Escape closes. The single-key shortcuts
//! work whenever no text field has focus; `?` lists them.

use eframe::egui::{self, Key, Modifiers};

use crate::export::Format;
use crate::map_theme::MapTheme;
use crate::state::{Choice, MyApp};

/// Most matches the palette lists.
const LISTED: usize = 12;

/// The palette's and the shortcut sheet's open state.
#[derive(Debug, Clone, Default)]
pub(crate) struct Palette {
    /// Whether the palette is open.
    open: bool,
    /// What the user typed.
    query: String,
    /// The highlighted match, by position in the list.
    selected: usize,
    /// Whether the shortcut sheet is open.
    sheet: bool,
}

/// Something the palette or a shortcut can do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Action {
    /// Switch to a generator.
    Select(Choice),
    /// Switch the map theme.
    Theme(MapTheme),
    /// Roll a new seed and regenerate.
    NewSeed,
    /// Open the timeline, or play and pause it.
    Animate,
    /// Fit the map to the canvas.
    Fit,
    /// Copy the link to this map.
    CopyLink,
    /// Export the map.
    Export(Format),
    /// Switch between light and dark chrome.
    LightDark,
    /// Undo the last generator, seed or parameter change.
    Undo,
    /// Redo an undone change.
    Redo,
    /// Show the shortcut sheet.
    Shortcuts,
    /// Open or close the compare view.
    Compare,
}

/// One line of the palette.
struct Entry {
    /// What the line says.
    label: String,
    /// The kind of entry, shown dimmed.
    group: &'static str,
    /// The shortcut, if the entry has one.
    keys: &'static str,
    /// What running it does.
    action: Action,
}

/// The single-key and modifier shortcuts, for the sheet: keys and what they do.
const SHORTCUTS: [(&str, &str); 11] = [
    ("Ctrl+K", "Open the command palette"),
    ("N", "Roll a new seed"),
    ("Space", "Animate, then play and pause"),
    ("Left, Right", "Step the timeline"),
    ("Home, End", "First step, finished map"),
    ("F", "Fit the map to the canvas"),
    ("T", "Next map theme"),
    ("C", "Compare generators side by side"),
    ("Ctrl+Z", "Undo"),
    ("Ctrl+Shift+Z, Ctrl+Y", "Redo"),
    ("?", "Show these shortcuts"),
];

/// Handles the shortcuts and draws the palette and the sheet when they are open.
pub(crate) fn show(app: &mut MyApp, ctx: &egui::Context) {
    if let Some(action) = shortcut(app, ctx) {
        run(app, ctx, action);
    }

    if app.palette.open
        && let Some(action) = palette(app, ctx)
    {
        app.palette.open = false;
        run(app, ctx, action);
    }

    if app.palette.sheet {
        sheet(app, ctx);
    }
}

/// Returns the action of the shortcut pressed this frame, if any. Single keys are ignored
/// while a text field or the palette has focus.
fn shortcut(app: &mut MyApp, ctx: &egui::Context) -> Option<Action> {
    if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::K)) {
        app.palette = Palette {
            open: !app.palette.open,
            ..Palette::default()
        };
        return None;
    }

    let typing = ctx.memory(|m| m.focused().is_some());
    if typing || app.palette.open || app.palette.sheet {
        return None;
    }

    ctx.input_mut(|i| {
        let redo = i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
            || i.consume_key(Modifiers::COMMAND, Key::Y);
        let bindings = [
            (redo, Action::Redo),
            (i.consume_key(Modifiers::COMMAND, Key::Z), Action::Undo),
            (i.consume_key(Modifiers::NONE, Key::N), Action::NewSeed),
            (i.consume_key(Modifiers::NONE, Key::F), Action::Fit),
            (i.consume_key(Modifiers::NONE, Key::C), Action::Compare),
            (
                i.consume_key(Modifiers::NONE, Key::T),
                Action::Theme(next_theme(app.map_theme)),
            ),
            (i.key_pressed(Key::Questionmark), Action::Shortcuts),
        ];
        let animate = app.timeline.is_none() && i.consume_key(Modifiers::NONE, Key::Space);

        bindings
            .into_iter()
            .find_map(|(pressed, action)| pressed.then_some(action))
            .or_else(|| animate.then_some(Action::Animate))
    })
}

/// Returns the theme after `theme` in switcher order.
fn next_theme(theme: MapTheme) -> MapTheme {
    let at = MapTheme::ALL.iter().position(|&t| t == theme).unwrap_or(0);
    MapTheme::ALL[(at + 1) % MapTheme::ALL.len()]
}

/// Runs `action`.
pub(crate) fn run(app: &mut MyApp, ctx: &egui::Context, action: Action) {
    match action {
        Action::Select(choice) => crate::select(app, choice),
        Action::Theme(theme) => app.map_theme = theme,
        Action::NewSeed => crate::panels::roll_seed(app),
        Action::Animate => crate::timeline::start(app),
        Action::Fit => crate::panels::fit_view(app),
        Action::CopyLink => ctx.copy_text(crate::link::url(&crate::link::encode(app, ctx.theme()))),
        Action::Export(format) => {
            let now = ctx.input(|i| i.time);
            app.notice = Some((crate::export::export(app, format, ctx.theme()), now + 4.0));
        }
        Action::LightDark => ctx.set_theme(match ctx.theme() {
            egui::Theme::Dark => egui::Theme::Light,
            egui::Theme::Light => egui::Theme::Dark,
        }),
        Action::Undo => {
            if let Some(snapshot) = app.history.undo() {
                restore(app, snapshot);
            }
        }
        Action::Redo => {
            if let Some(snapshot) = app.history.redo() {
                restore(app, snapshot);
            }
        }
        Action::Shortcuts => app.palette.sheet = true,
        Action::Compare => app.compare.toggle(app.choice),
    }
}

/// Shows a generator and settings from the history.
fn restore(app: &mut MyApp, (choice, settings): crate::history::Snapshot) {
    app.choice = choice;
    app.seed_input = settings.seed.to_string();
    app.settings = settings;
    app.reveal_choice = true;
    crate::regenerate(app);
}

/// Returns every palette entry for the current state.
fn entries(app: &MyApp) -> Vec<Entry> {
    let action = |label: &str, keys: &'static str, action: Action| Entry {
        label: label.to_owned(),
        group: "Action",
        keys,
        action,
    };
    let mut entries = vec![
        action("Roll a new seed", "N", Action::NewSeed),
        action("Animate the generation", "Space", Action::Animate),
        action("Fit view", "F", Action::Fit),
        action("Copy link", "", Action::CopyLink),
        action("Switch light and dark", "", Action::LightDark),
        action("Compare generators side by side", "C", Action::Compare),
        action("Show keyboard shortcuts", "?", Action::Shortcuts),
    ];
    if app.history.can_undo() {
        entries.push(action("Undo", "Ctrl+Z", Action::Undo));
    }

    if app.history.can_redo() {
        entries.push(action("Redo", "Ctrl+Shift+Z", Action::Redo));
    }

    entries.extend(
        Format::ALL
            .into_iter()
            .filter(|f| f.unavailable(app).is_none())
            .map(|f| Entry {
                label: format!("Export {}", f.label()),
                group: "Export",
                keys: "",
                action: Action::Export(f),
            }),
    );
    entries.extend(MapTheme::ALL.into_iter().map(|theme| Entry {
        label: theme.name().to_owned(),
        group: "Map theme",
        keys: "",
        action: Action::Theme(theme),
    }));
    entries.extend(Choice::all().into_iter().map(|choice| Entry {
        label: choice.name().to_owned(),
        group: "Generator",
        keys: "",
        action: Action::Select(choice),
    }));

    entries
}

/// Returns how well `query` matches `text`, higher is better, or `None` when the query's
/// characters do not all appear in order. Matches at word starts and runs of consecutive
/// characters score more; shorter texts break ties.
fn score(query: &str, text: &str) -> Option<i32> {
    let text: Vec<char> = text.to_lowercase().chars().collect();
    let mut at = 0;
    let mut total = 0;
    let mut previous: Option<usize> = None;
    for wanted in query.to_lowercase().chars().filter(|c| !c.is_whitespace()) {
        let found = (at..text.len()).find(|&i| text[i] == wanted)?;
        let word_start = found == 0 || !text[found - 1].is_alphanumeric();
        total +=
            1 + 8 * i32::from(word_start) + 5 * i32::from(previous == Some(found.wrapping_sub(1)));
        previous = Some(found);
        at = found + 1;
    }

    Some(total * 4 - i32::try_from(text.len()).unwrap_or(i32::MAX))
}

/// Returns the entries matching the query, best first.
fn matches(app: &MyApp) -> Vec<Entry> {
    let query = app.palette.query.trim();
    let mut scored: Vec<(i32, Entry)> = entries(app)
        .into_iter()
        .filter_map(|entry| {
            let best = score(query, &entry.label).max(score(query, entry.group).map(|s| s - 20));
            best.map(|s| (s, entry))
        })
        .collect();
    if !query.is_empty() {
        scored.sort_by_key(|(s, _)| -s);
    }

    scored
        .into_iter()
        .take(LISTED)
        .map(|(_, entry)| entry)
        .collect()
}

/// Draws the palette; returns the action the user ran.
fn palette(app: &mut MyApp, ctx: &egui::Context) -> Option<Action> {
    let found = matches(app);
    let last = found.len().saturating_sub(1);
    ctx.input_mut(|i| {
        if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
            app.palette.selected = (app.palette.selected + 1).min(last);
        }

        if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
            app.palette.selected = app.palette.selected.saturating_sub(1);
        }
    });
    app.palette.selected = app.palette.selected.min(last);
    let enter = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));

    let mut chosen = None;
    let modal = egui::Modal::new(egui::Id::unique("command-palette"))
        .area(
            egui::Modal::default_area(egui::Id::unique("command-palette"))
                .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 96.0)),
        )
        .show(ctx, |ui| {
            ui.set_width(520.0);
            let field = ui.add(
                egui::TextEdit::singleline(&mut app.palette.query)
                    .hint_text("Find a generator, theme or action")
                    .desired_width(f32::INFINITY),
            );
            field.request_focus();
            if field.changed() {
                app.palette.selected = 0;
            }

            ui.add_space(8.0);
            if found.is_empty() {
                ui.label(egui::RichText::new("Nothing matches. Try fewer letters.").weak());
            }

            for (i, entry) in found.iter().enumerate() {
                if row(ui, entry, i == app.palette.selected) || (enter && i == app.palette.selected)
                {
                    chosen = Some(entry.action);
                }
            }
        });
    if modal.should_close() {
        app.palette.open = false;
    }

    chosen
}

/// Draws one palette line: the label, its group dimmed and its shortcut on the right;
/// returns whether it was clicked.
fn row(ui: &mut egui::Ui, entry: &Entry, selected: bool) -> bool {
    let inner = ui.horizontal(|ui| {
        ui.set_min_width(ui.available_width());
        let label = ui.selectable_label(selected, &entry.label);
        ui.label(egui::RichText::new(entry.group).small().weak());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(entry.keys).monospace().weak());
        });

        label.clicked()
    });
    if selected {
        inner.response.scroll_to_me(None);
    }

    inner.inner || inner.response.interact(egui::Sense::click()).clicked()
}

/// Draws the shortcut sheet.
fn sheet(app: &mut MyApp, ctx: &egui::Context) {
    let modal = egui::Modal::new(egui::Id::unique("shortcut-sheet")).show(ctx, |ui| {
        ui.heading("Keyboard shortcuts");
        ui.add_space(8.0);
        egui::Grid::new("shortcuts")
            .num_columns(2)
            .spacing([24.0, 6.0])
            .show(ui, |ui| {
                for (keys, what) in SHORTCUTS {
                    ui.label(egui::RichText::new(keys).monospace());
                    ui.label(what);
                    ui.end_row();
                }
            });
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new("Single keys work whenever no text field has focus.")
                .small()
                .weak(),
        );
    });
    if modal.should_close() {
        app.palette.sheet = false;
    }
}

/// Tests of the fuzzy matching.
#[cfg(test)]
mod tests {
    use super::*;

    /// Letters in order match, out of order do not, and word starts beat letters inside
    /// words.
    #[test]
    fn fuzzy_matching() {
        assert!(score("rb", "Recursive backtracker").is_some());
        assert!(score("br", "Recursive backtracker").is_some());
        assert!(score("zz", "Recursive backtracker").is_none());
        assert!(score("hk", "Hunt and kill") > score("hk", "Hex backtracker kind"));
    }

    /// The palette finds a generator by its initials, best first.
    #[test]
    fn the_palette_finds_generators() {
        let mut app = MyApp::default();
        app.palette.query = "rooms maz".to_owned();
        let found = matches(&app);

        assert_eq!(found[0].label, "Rooms and mazes");
    }
}
