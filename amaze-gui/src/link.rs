//! Shareable links: the generator, its settings and the theme as a URL fragment such as
//! `g=bsp&seed=7&w=80&h=50&min-leaf=8&theme=dark&look=ink`.
//!
//! On the web the fragment lives in the address bar and follows every change; natively it
//! is the first command-line argument.

use crate::map_theme::MapTheme;
use amaze::registry::Settings;
use eframe::egui::Theme;

use crate::state::{Choice, MyApp};

/// The largest width or height a link or the inspector may ask for.
pub(crate) const MAX_SIZE: usize = 400;

/// The smallest width or height a link or the inspector may ask for.
pub(crate) const MIN_SIZE: usize = 2;

/// Returns the fragment, without `#`, that reproduces the current map in `theme`.
pub(crate) fn encode(app: &MyApp, theme: Theme) -> String {
    let settings = match app.choice {
        Choice::Registry(generator) => generator.to_query(&app.settings),
        _ => format!(
            "seed={}&w={}&h={}",
            app.settings.seed, app.settings.width, app.settings.height
        ),
    };
    let theme = match theme {
        Theme::Light => "light",
        Theme::Dark => "dark",
    };

    format!(
        "g={}&{settings}&theme={theme}&look={}",
        app.choice.id(),
        app.map_theme.id()
    )
}

/// What a link asks for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Link {
    /// The generator.
    pub(crate) choice: Choice,
    /// Its settings, with the size inside the inspector's range.
    pub(crate) settings: Settings,
    /// The theme, if the link names one.
    pub(crate) theme: Option<Theme>,
    /// The map theme, if the link names a known one.
    pub(crate) look: Option<MapTheme>,
}

/// Reads a fragment written by [`encode`]; a leading `#` is ignored. Returns `None` when
/// it names no known generator. Values that do not parse keep the generator's defaults,
/// so an old link still opens the right generator.
pub(crate) fn decode(fragment: &str, seed: u64) -> Option<Link> {
    let fragment = fragment.trim_start_matches('#');
    let mut id = None;
    let mut theme = None;
    let mut look = None;
    let mut rest = Vec::new();
    for pair in fragment.split('&') {
        match pair.split_once('=') {
            Some(("g", value)) => id = Some(value),
            Some(("theme", "light")) => theme = Some(Theme::Light),
            Some(("theme", "dark")) => theme = Some(Theme::Dark),
            Some(("theme", _)) => {}
            Some(("look", value)) => look = MapTheme::from_id(value),
            _ => rest.push(pair),
        }
    }

    let id = id?;
    let choice = Choice::all().into_iter().find(|c| c.id() == id)?;
    let mut settings = read_settings(choice, &rest.join("&"), seed);
    settings.width = settings.width.clamp(MIN_SIZE, MAX_SIZE);
    settings.height = settings.height.clamp(MIN_SIZE, MAX_SIZE);

    Some(Link {
        choice,
        settings,
        theme,
        look,
    })
}

/// Reads the settings of `choice` from `query`, starting from its defaults with `seed`.
/// Each key is read on its own: one that does not parse, or that the generator lacks,
/// keeps its default, and parameter values are clamped to their range.
fn read_settings(choice: Choice, query: &str, seed: u64) -> Settings {
    let mut settings = choice.default_settings(seed);
    for (key, value) in query.split('&').filter_map(|pair| pair.split_once('=')) {
        match key {
            "seed" => settings.seed = value.parse().unwrap_or(settings.seed),
            "w" => settings.width = value.parse().unwrap_or(settings.width),
            "h" => settings.height = value.parse().unwrap_or(settings.height),
            _ => {
                if let Choice::Registry(generator) = choice
                    && let Some(i) = generator.params.iter().position(|p| p.id == key)
                    && let Ok(parsed) = generator.parse_query(&format!("{key}={value}"))
                {
                    settings.values[i] = generator.params[i].clamp(parsed.values[i]);
                }
            }
        }
    }

    settings
}

/// Returns the link the app was opened with: the page's fragment on the web.
#[cfg(target_arch = "wasm32")]
pub(crate) fn initial() -> Option<String> {
    eframe::web_sys::window()?.location().hash().ok()
}

/// Returns the link the app was opened with: the first command-line argument natively.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn initial() -> Option<String> {
    std::env::args().nth(1)
}

/// Shows `fragment` in the address bar without adding a history entry.
#[cfg(target_arch = "wasm32")]
pub(crate) fn publish(fragment: &str) {
    if let Some(history) = eframe::web_sys::window().and_then(|w| w.history().ok()) {
        // A failure only leaves the old fragment in the address bar.
        let _ = history.replace_state_with_url(
            &eframe::wasm_bindgen::JsValue::NULL,
            "",
            Some(&format!("#{fragment}")),
        );
    }
}

/// Does nothing natively: there is no address bar to update.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const fn publish(_fragment: &str) {}

/// Returns the full link to `fragment`: the page address on the web.
#[cfg(target_arch = "wasm32")]
pub(crate) fn url(fragment: &str) -> String {
    let page = eframe::web_sys::window()
        .and_then(|w| w.location().href().ok())
        .unwrap_or_default();
    let page = page.split('#').next().unwrap_or_default();

    format!("{page}#{fragment}")
}

/// Returns the link to `fragment` natively: the fragment itself, which the app accepts as
/// its first argument.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn url(fragment: &str) -> String {
    format!("#{fragment}")
}

/// Round trips and robustness of links.
#[cfg(test)]
mod tests {
    use super::*;

    /// Finds the browser entry called `name`.
    fn choice(name: &str) -> Choice {
        Choice::all()
            .into_iter()
            .find(|c| c.name() == name)
            .expect("the browser lists it")
    }

    /// Builds an app showing `choice` with `settings`, without generating.
    fn app_with(choice: Choice, settings: Settings) -> MyApp {
        MyApp {
            choice,
            settings,
            ..MyApp::default()
        }
    }

    /// Every generator in the browser reads back what it wrote.
    #[test]
    fn every_generator_round_trips() {
        for choice in Choice::all() {
            let mut settings = choice.default_settings(42);
            settings.width = 17;
            settings.height = 11;
            let app = app_with(choice, settings.clone());

            let link = decode(&encode(&app, Theme::Dark), 0).expect("decodes");

            assert_eq!(link.choice, choice);
            assert_eq!(link.settings, settings, "{}", choice.name());
            assert_eq!(link.theme, Some(Theme::Dark));
        }
    }

    /// No two browser entries share a link id.
    #[test]
    fn ids_are_unique() {
        let mut ids: Vec<String> = Choice::all().iter().map(Choice::id).collect();
        let count = ids.len();
        ids.sort();
        ids.dedup();

        assert_eq!(ids.len(), count);
    }

    /// Oversized maps are capped and unreadable values fall back to the defaults.
    #[test]
    fn sizes_are_clamped_and_bad_values_keep_defaults() {
        let eller = choice("Eller");
        let link = decode("#g=eller&w=100000&h=x&seed=9", 1).expect("decodes");

        assert_eq!(link.choice, eller);
        assert_eq!(link.settings.width, MAX_SIZE);
        assert_eq!(link.settings.height, eller.default_settings(1).height);
        assert_eq!(link.settings.seed, 9);
        assert_eq!(link.theme, None);
    }

    /// Out-of-range values are clamped, and a bad key spoils only itself.
    #[test]
    fn registry_values_are_clamped_and_read_per_key() {
        let link =
            decode("#g=noise-caves&noise=99&seed=9&bogus=1&w=60&octaves=x", 1).expect("decodes");
        let defaults = link.choice.default_settings(9);

        assert_eq!(link.settings.seed, 9);
        assert_eq!(link.settings.width, 60);
        assert_eq!(link.settings.values, defaults.values);

        let link = decode("#g=caves&fill=NaN&generations=99", 1).expect("decodes");
        let defaults = link.choice.default_settings(1);
        assert_eq!(link.settings.values[0], defaults.values[0]);
        assert_eq!(link.settings.values[1], amaze::registry::Value::Int(20));
        assert_eq!(link.settings.seed, 1);
    }

    /// A link without a known generator is not applied.
    #[test]
    fn unknown_generators_are_ignored() {
        assert_eq!(decode("g=nope&seed=1", 0), None);
        assert_eq!(decode("", 0), None);
    }
}
