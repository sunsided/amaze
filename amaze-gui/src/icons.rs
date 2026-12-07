//! Phosphor icon glyphs (MIT), drawn with the subset icon font that [`crate::theme`] installs.
//!
//! Add an icon here, then run `assets/fonts/subset.py` to put its glyph into the font.

use eframe::egui;

/// Draws a button that shows only `icon`, with `label` as its tooltip and as the name
/// screen readers announce, since the glyph alone means nothing to them.
pub(crate) fn button(ui: &mut egui::Ui, icon: &str, label: &str) -> egui::Response {
    let response = ui.button(icon).on_hover_text(label);
    let enabled = ui.is_enabled();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));

    response
}

/// Start the animation.
pub(crate) const PLAY: &str = "\u{E3D0}";

/// Roll a new seed.
pub(crate) const DICE_FIVE: &str = "\u{E1EE}";

/// Light mode.
pub(crate) const SUN: &str = "\u{E472}";

/// Dark mode.
pub(crate) const MOON: &str = "\u{E330}";

/// Fit to view.
pub(crate) const CORNERS_OUT: &str = "\u{E1D0}";

/// Search.
pub(crate) const MAGNIFYING_GLASS: &str = "\u{E30C}";

/// Mazes.
pub(crate) const GRID_FOUR: &str = "\u{E296}";

/// Dungeons and caves.
pub(crate) const MAP_TRIFOLD: &str = "\u{E31A}";

/// Cities.
pub(crate) const BUILDINGS: &str = "\u{E102}";

/// Reset to defaults.
pub(crate) const ARROW_COUNTER_CLOCKWISE: &str = "\u{E038}";

/// A chain link: copy a shareable link.
pub(crate) const LINK: &str = "\u{E2E2}";

/// Pause the timeline.
pub(crate) const PAUSE: &str = "\u{E39E}";

/// Back to the first step.
pub(crate) const SKIP_BACK: &str = "\u{E5A4}";

/// Ahead to the finished map.
pub(crate) const SKIP_FORWARD: &str = "\u{E5A6}";

/// One step back.
pub(crate) const CARET_LEFT: &str = "\u{E138}";

/// One step ahead.
pub(crate) const CARET_RIGHT: &str = "\u{E13A}";

/// Start over after the last step.
pub(crate) const REPEAT: &str = "\u{E3F6}";

/// Close the timeline.
pub(crate) const X: &str = "\u{E4F6}";

/// Export the map.
pub(crate) const DOWNLOAD: &str = "\u{E20C}";

/// Columns side by side: compare mode.
pub(crate) const COLUMNS: &str = "\u{E546}";

/// A plus sign: add.
pub(crate) const PLUS: &str = "\u{E3D4}";

/// A list: the generator browser on narrow screens.
pub(crate) const LIST: &str = "\u{E2F0}";

/// Sliders: the inspector on narrow screens.
pub(crate) const SLIDERS_HORIZONTAL: &str = "\u{E434}";

/// Open the source repository.
pub(crate) const GITHUB_LOGO: &str = "\u{E576}";
