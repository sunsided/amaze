//! The drafting-table design system of `docs/gui/SPEC.md`: colour tokens for light and
//! dark mode, the type scale, spacing and radii, and the embedded fonts, applied to egui
//! once at start-up.
//!
//! Only the chrome is styled here. Map colours belong to the map themes.

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow,
    Stroke, Style, TextStyle, Theme, Visuals, vec2,
};
use std::sync::Arc;

/// Atkinson Hyperlegible, Latin subset (SIL OFL 1.1).
const REGULAR: &[u8] = include_bytes!("../assets/fonts/AtkinsonHyperlegible-Regular.subset.ttf");

/// Atkinson Hyperlegible Bold, Latin subset (SIL OFL 1.1).
const BOLD: &[u8] = include_bytes!("../assets/fonts/AtkinsonHyperlegible-Bold.subset.ttf");

/// Atkinson Hyperlegible Mono at weight 400, Latin subset (SIL OFL 1.1).
const MONO: &[u8] = include_bytes!("../assets/fonts/AtkinsonHyperlegibleMono-Regular.subset.ttf");

/// The Phosphor glyphs named in [`crate::icons`] (MIT).
const ICONS: &[u8] = include_bytes!("../assets/fonts/Phosphor.subset.ttf");

/// Font family of bold text, such as the generator name in the inspector.
pub(crate) const BOLD_FAMILY: &str = "bold";

/// Text style of the generator name in the inspector, 22 px bold.
pub(crate) const TITLE: &str = "title";

/// Base spacing unit in points; every gap is a multiple of it.
const UNIT: f32 = 4.0;

/// The chrome colours of one mode, named as in the spec.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Palette {
    /// Window background and panels.
    pub(crate) vellum: Color32,
    /// Raised surfaces: inspector cards, popovers, text fields.
    pub(crate) sheet: Color32,
    /// Text, icons and strokes.
    pub(crate) ink: Color32,
    /// Secondary text, rulers and disabled controls.
    pub(crate) ink_faint: Color32,
    /// The one saturated colour: solution path, focus ring, playhead, selection. Never
    /// carries text.
    pub(crate) highlighter: Color32,
    /// The live generation frontier and the "running" state.
    pub(crate) frontier: Color32,
    /// Errors and unsolvable warnings.
    pub(crate) alert: Color32,
}

impl Palette {
    /// Light mode: navy ink on cool vellum.
    pub(crate) const LIGHT: Self = Self {
        vellum: Color32::from_rgb(0xE9, 0xED, 0xF2),
        sheet: Color32::from_rgb(0xF7, 0xF9, 0xFB),
        ink: Color32::from_rgb(0x1F, 0x2A, 0x44),
        ink_faint: Color32::from_rgb(0x5A, 0x66, 0x79),
        highlighter: Color32::from_rgb(0xF2, 0xC2, 0x30),
        frontier: Color32::from_rgb(0x2A, 0x9D, 0x8F),
        alert: Color32::from_rgb(0xC2, 0x41, 0x3A),
    };

    /// Dark mode: pale ink on a night-blue table.
    pub(crate) const DARK: Self = Self {
        vellum: Color32::from_rgb(0x17, 0x20, 0x2D),
        sheet: Color32::from_rgb(0x1E, 0x29, 0x38),
        ink: Color32::from_rgb(0xD6, 0xDE, 0xE8),
        ink_faint: Color32::from_rgb(0x85, 0x93, 0xA8),
        highlighter: Color32::from_rgb(0xF2, 0xC2, 0x30),
        frontier: Color32::from_rgb(0x3F, 0xBF, 0xAE),
        alert: Color32::from_rgb(0xE0, 0x6A, 0x60),
    };

    /// Returns the palette of `theme`.
    pub(crate) const fn of(theme: Theme) -> Self {
        match theme {
            Theme::Light => Self::LIGHT,
            Theme::Dark => Self::DARK,
        }
    }

    /// Returns the 1 px rule that separates surfaces: `ink` at 12 % opacity.
    fn rule(&self) -> Stroke {
        Stroke::new(1.0_f32, self.ink.gamma_multiply(0.12))
    }
}

/// Installs the fonts and both modes' styles; egui follows the system's mode until the
/// user picks one.
pub(crate) fn install(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    let calm = reduced_motion();
    for theme in [Theme::Light, Theme::Dark] {
        let mut style = style(theme);
        if calm {
            style.animation_time = 0.0;
        }

        ctx.set_style_of(theme, style);
    }
}

/// Returns whether the system asks for reduced motion. Only the web build can tell, from
/// `prefers-reduced-motion`; with it, widgets stop animating and the canvas zooms and
/// pans without easing or gliding.
fn reduced_motion() -> bool {
    #[cfg(target_arch = "wasm32")]
    return eframe::web_sys::window()
        .and_then(|window| window.match_media("(prefers-reduced-motion: reduce)").ok())
        .flatten()
        .is_some_and(|query| query.matches());
    #[cfg(not(target_arch = "wasm32"))]
    false
}

/// Returns Atkinson Hyperlegible for text and Atkinson Hyperlegible Mono for seeds, each
/// followed by the icon font and egui's own fonts for glyphs outside the subsets.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    for (name, bytes) in [
        ("atkinson", REGULAR),
        ("atkinson-bold", BOLD),
        ("atkinson-mono", MONO),
        ("phosphor", ICONS),
    ] {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    }

    let fallbacks = |first: &str, family: &FontFamily, fonts: &FontDefinitions| {
        let mut list = vec![first.to_owned(), "phosphor".to_owned()];
        list.extend(fonts.families.get(family).cloned().unwrap_or_default());
        list
    };
    let proportional = fallbacks("atkinson", &FontFamily::Proportional, &fonts);
    let monospace = fallbacks("atkinson-mono", &FontFamily::Monospace, &fonts);
    let bold = fallbacks("atkinson-bold", &FontFamily::Proportional, &fonts);
    fonts
        .families
        .insert(FontFamily::Proportional, proportional);
    fonts.families.insert(FontFamily::Monospace, monospace);
    fonts
        .families
        .insert(FontFamily::Name(BOLD_FAMILY.into()), bold);

    fonts
}

/// Returns the complete style of `theme`: type scale, spacing and visuals.
fn style(theme: Theme) -> Style {
    let mut style = Style {
        visuals: visuals(Palette::of(theme), theme),
        animation_time: 0.16,
        ..Style::default()
    };
    let bold = FontFamily::Name(BOLD_FAMILY.into());
    style.text_styles = [
        (TextStyle::Small, FontId::proportional(12.0)),
        (TextStyle::Body, FontId::proportional(14.0)),
        (TextStyle::Button, FontId::proportional(14.0)),
        (TextStyle::Heading, FontId::new(17.5, bold.clone())),
        (TextStyle::Monospace, FontId::monospace(13.0)),
        (TextStyle::Name(TITLE.into()), FontId::new(22.0, bold)),
    ]
    .into();

    let spacing = &mut style.spacing;
    spacing.item_spacing = vec2(2.0 * UNIT, 2.0 * UNIT);
    spacing.button_padding = vec2(2.0 * UNIT, UNIT);
    spacing.window_margin = Margin::same(12);
    spacing.menu_margin = Margin::same(8);
    spacing.interact_size.y = 7.0 * UNIT;
    spacing.slider_width = 160.0;
    spacing.combo_width = 160.0;

    style
}

/// Returns egui's visuals painted with `palette`: depth from `sheet` against `vellum`
/// and a faint ink rule, no shadows except one soft one under popovers.
fn visuals(palette: Palette, theme: Theme) -> Visuals {
    let mut visuals = match theme {
        Theme::Light => Visuals::light(),
        Theme::Dark => Visuals::dark(),
    };
    let rule = palette.rule();
    let control = CornerRadius::same(2);
    let card = CornerRadius::same(6);

    visuals.override_text_color = None;
    visuals.weak_text_color = Some(palette.ink_faint);
    visuals.panel_fill = palette.vellum;
    visuals.window_fill = palette.sheet;
    visuals.window_stroke = rule;
    visuals.window_corner_radius = card;
    visuals.window_shadow = Shadow::NONE;
    visuals.menu_corner_radius = card;
    visuals.popup_shadow = Shadow {
        offset: [0, 4],
        blur: 16,
        spread: 0,
        color: Color32::from_black_alpha(40),
    };
    visuals.faint_bg_color = palette.sheet;
    visuals.extreme_bg_color = palette.sheet;
    visuals.text_edit_bg_color = Some(palette.sheet);
    visuals.code_bg_color = palette.sheet;
    visuals.hyperlink_color = palette.frontier;
    visuals.warn_fg_color = palette.alert;
    visuals.error_fg_color = palette.alert;
    // Selected rows get a faint ink wash; the highlighter never sits under text.
    visuals.selection.bg_fill = palette.ink.gamma_multiply(0.14);
    // egui draws selected text in the selection stroke colour.
    visuals.selection.stroke = Stroke::new(1.0_f32, palette.ink);
    visuals.text_cursor.stroke = Stroke::new(2.0_f32, palette.ink);

    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = palette.vellum;
    widgets.noninteractive.weak_bg_fill = palette.vellum;
    widgets.noninteractive.bg_stroke = rule;
    widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, palette.ink);
    widgets.noninteractive.corner_radius = control;
    for (state, border) in [
        (&mut widgets.inactive, rule),
        (
            &mut widgets.hovered,
            Stroke::new(1.0_f32, palette.ink_faint),
        ),
        (&mut widgets.active, Stroke::new(1.0_f32, palette.ink)),
        (&mut widgets.open, Stroke::new(1.0_f32, palette.ink_faint)),
    ] {
        state.bg_fill = palette.sheet;
        state.weak_bg_fill = palette.sheet;
        state.bg_stroke = border;
        state.fg_stroke = Stroke::new(1.0_f32, palette.ink);
        state.corner_radius = control;
        state.expansion = 0.0;
    }

    visuals
}

/// Tests of the chrome colours.
#[cfg(test)]
mod tests {
    use super::*;

    /// Returns the WCAG contrast ratio of two opaque colours.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let luminance = |c: Color32| {
            let [r, g, b, _] = c.to_array().map(|v| {
                let v = f32::from(v) / 255.0;
                if v <= 0.040_45 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            });
            0.2126 * r + 0.7152 * g + 0.0722 * b
        };
        let (x, y) = (luminance(a), luminance(b));

        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    /// Body text and weak text pass WCAG AA (4.5:1) on panels and on cards in both modes.
    #[test]
    fn text_meets_wcag_aa() {
        for theme in [Theme::Light, Theme::Dark] {
            let palette = Palette::of(theme);
            for text in [palette.ink, palette.ink_faint] {
                for ground in [palette.vellum, palette.sheet] {
                    let ratio = contrast(text, ground);
                    assert!(
                        ratio >= 4.5,
                        "{theme:?}: {text:?} on {ground:?} is {ratio:.2}"
                    );
                }
            }
        }
    }
}
