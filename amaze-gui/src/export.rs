//! Exporting the map on the canvas: a PNG image in the canvas colours, an SVG drawing, the
//! grid as JSON and a Moving AI `.map` for path-finding benchmarks.
//!
//! The web build downloads the file through the browser; the native build saves it to the
//! Downloads folder, or the working directory when there is none.

use amaze::moving_ai::MovingAiMap;
use amaze::renderers::{SvgStyle, passages_svg, tiles_svg};
use amaze::representations::PassabilityGrid;
use amaze::topology::{PassageGrid, SquareTopology};
use eframe::egui::{self, Color32};

use crate::state::{Mode, MyApp};

/// Longest side of an exported PNG in pixels, before rounding to whole texels.
const PNG_SIDE: usize = 2048;

/// A file format the map can be exported to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    /// A raster image in the canvas colours.
    Png,
    /// A vector drawing.
    Svg,
    /// The grid and the settings that made it.
    Json,
    /// An octile grid map for path-finding benchmarks.
    MovingAi,
}

impl Format {
    /// Every format, in menu order.
    pub(crate) const ALL: [Self; 4] = [Self::Png, Self::Svg, Self::Json, Self::MovingAi];

    /// Returns the menu label.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Png => "PNG image",
            Self::Svg => "SVG drawing",
            Self::Json => "JSON data",
            Self::MovingAi => "Moving AI map",
        }
    }

    /// Returns one sentence on what the file holds.
    pub(crate) const fn hint(self) -> &'static str {
        match self {
            Self::Png => "The map in the canvas colours, up to 2048 pixels across",
            Self::Svg => "Walls as vector paths, or tiles as rectangles, for print and editing",
            Self::Json => "The grid with the generator and settings that made it",
            Self::MovingAi => "An octile .map for path-finding benchmarks",
        }
    }

    /// Returns the file extension.
    const fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Svg => "svg",
            Self::Json => "json",
            Self::MovingAi => "map",
        }
    }

    /// Returns the media type.
    const fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Svg => "image/svg+xml",
            Self::Json => "application/json",
            Self::MovingAi => "text/plain",
        }
    }

    /// Returns why the current map cannot be exported in this format, if it cannot.
    pub(crate) fn unavailable(self, app: &MyApp) -> Option<&'static str> {
        let hex = is_hex(app);
        match self {
            Self::Png if hex => Some("PNG is not available for hex mazes yet; use SVG"),
            Self::MovingAi if hex => Some("Moving AI maps are square grids"),
            _ => None,
        }
    }
}

/// Exports the current map as `format`, with its link in `theme`, and saves it; returns a
/// line for the user.
pub(crate) fn export(app: &mut MyApp, format: Format, theme: egui::Theme) -> String {
    // Export the finished map of the current settings, not a pending or half-replayed one.
    crate::flush(app);
    crate::timeline::close(app);
    let name = format!(
        "{}-{}-{}x{}.{}",
        app.choice.id(),
        app.settings.seed,
        app.settings.width,
        app.settings.height,
        format.extension()
    );
    let bytes = match format {
        Format::Png => png(app),
        Format::Svg => Ok(svg(app).into_bytes()),
        Format::Json => json(app, theme).map(String::into_bytes),
        Format::MovingAi => Ok(moving_ai(app).into_bytes()),
    };

    match bytes.and_then(|bytes| save(&name, &bytes, format.mime())) {
        Ok(done) => done,
        Err(error) => format!("Export failed: {error}"),
    }
}

/// Returns whether the canvas shows a hex maze.
fn is_hex(app: &MyApp) -> bool {
    #[cfg(feature = "generators-hex")]
    return app.mode == Mode::Maze && app.choice.is_hex();
    #[cfg(not(feature = "generators-hex"))]
    {
        let _ = app;
        false
    }
}

/// Encodes the canvas image of the map as PNG, scaled up by whole texels.
fn png(app: &MyApp) -> Result<Vec<u8>, String> {
    let image = crate::render::map_image(app).ok_or("this map has no image")?;
    let [width, height] = image.resolution();
    let factor = (PNG_SIDE / width.max(height).max(1)).clamp(1, 16);
    let (w, h) = (width * factor, height * factor);
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            rgba.extend_from_slice(&image[(x / factor, y / factor)].to_srgba_unmultiplied());
        }
    }

    let mut bytes = Vec::new();
    let size = |n: usize| u32::try_from(n).map_err(|_| "image too large".to_owned());
    let mut encoder = png::Encoder::new(&mut bytes, size(w)?, size(h)?);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&rgba))
        .map_err(|e| e.to_string())?;

    Ok(bytes)
}

/// Draws the map as SVG: maze walls as paths, tile maps in their canvas colours.
fn svg(app: &MyApp) -> String {
    let style = SvgStyle::default();
    match app.mode {
        #[cfg(feature = "generators-hex")]
        Mode::Maze if app.choice.is_hex() => {
            app.hex_maze
                .lock()
                .unwrap()
                .as_ref()
                .map_or_else(String::new, |maze| {
                    passages_svg(
                        &PassageGrid::<amaze::topology::HexTopology>::from(maze),
                        &style,
                    )
                })
        }
        Mode::Maze => passages_svg(
            &PassageGrid::<SquareTopology>::from(&*app.maze.lock().unwrap()),
            &style,
        ),
        Mode::Dungeon | Mode::City => {
            let Some(image) = crate::render::map_image(app) else {
                return String::new();
            };
            let [width, height] = image.resolution();
            let tiles = SvgStyle {
                background: None,
                ..style
            };
            tiles_svg(width, height, &tiles, |x, y| Some(css(image[(x, y)])))
        }
    }
}

/// Returns `colour` as a CSS hex colour.
fn css(colour: Color32) -> String {
    let [r, g, b, _] = colour.to_srgba_unmultiplied();
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Serialises the map with the generator and the link that recreates it, encoded now so
/// it is right even while the address bar waits for a pending regeneration.
fn json(app: &MyApp, theme: egui::Theme) -> Result<String, String> {
    let map = match app.mode {
        #[cfg(feature = "generators-hex")]
        Mode::Maze if app.choice.is_hex() => serde_json::to_value(&*app.hex_maze.lock().unwrap()),
        Mode::Maze => serde_json::to_value(&*app.maze.lock().unwrap()),
        Mode::Dungeon => serde_json::to_value(&*app.dungeon.lock().unwrap()),
        Mode::City => serde_json::to_value(&app.city),
    }
    .map_err(|e| e.to_string())?;
    let document = serde_json::json!({
        "generator": app.choice.id(),
        "settings": crate::link::encode(app, theme),
        "map": map,
    });

    serde_json::to_string_pretty(&document).map_err(|e| e.to_string())
}

/// Writes the map as a Moving AI `.map`; mazes become a grid of cells and walls.
fn moving_ai(app: &MyApp) -> String {
    let map = match app.mode {
        Mode::Maze => MovingAiMap::from(&PassabilityGrid::from(&*app.maze.lock().unwrap())),
        Mode::Dungeon => MovingAiMap::from(&*app.dungeon.lock().unwrap()),
        Mode::City => MovingAiMap::from(&app.city),
    };

    map.to_string()
}

/// Hands `bytes` to the browser as a download named `name`.
#[cfg(target_arch = "wasm32")]
fn save(name: &str, bytes: &[u8], mime: &str) -> Result<String, String> {
    use wasm_bindgen::JsCast;

    let fail = |e: wasm_bindgen::JsValue| format!("{e:?}");
    let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes));
    let options = web_sys::BlobPropertyBag::new();
    options.set_type(mime);
    let blob =
        web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options).map_err(fail)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(fail)?;
    let document = web_sys::window()
        .and_then(|w| w.document())
        .ok_or("no document")?;
    let link: web_sys::HtmlAnchorElement = document
        .create_element("a")
        .map_err(fail)?
        .dyn_into()
        .map_err(|_| "not an anchor".to_owned())?;
    link.set_href(&url);
    link.set_download(name);
    link.click();
    web_sys::Url::revoke_object_url(&url).map_err(fail)?;

    Ok(format!("Downloaded {name}"))
}

/// Saves `bytes` as `name` in the Downloads folder, or the working directory when there
/// is none.
#[cfg(not(target_arch = "wasm32"))]
fn save(name: &str, bytes: &[u8], _mime: &str) -> Result<String, String> {
    let downloads = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(|home| std::path::PathBuf::from(home).join("Downloads"))
        .filter(|dir| dir.is_dir())
        .unwrap_or_default();
    let path = downloads.join(name);
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;

    Ok(format!("Saved {}", path.display()))
}

/// Tests of the exports.
#[cfg(test)]
mod tests {
    use super::*;

    /// Every export of the default map produces a file that starts like its format.
    #[test]
    fn exports_start_like_their_format() {
        let app = MyApp::default();

        assert!(png(&app).unwrap().starts_with(b"\x89PNG"));
        assert!(svg(&app).starts_with("<svg"));
        let json = json(&app, egui::Theme::Dark).unwrap();
        assert!(json.contains("\"generator\""));
        assert!(json.contains("\"settings\": \"g="), "{json}");
        assert!(moving_ai(&app).starts_with("type octile"));
    }
}
