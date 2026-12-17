//! The amaze GUI: generate, animate and explore mazes and dungeons.
//!
//! Natively, the first argument may be a link fragment copied from the app, such as
//! `'#g=bsp&seed=7&w=80&h=50'`, to open that map.

#![forbid(unsafe_code)]

mod analysis;
mod app;
mod camera;
mod command;
mod compare;
mod export;
mod generate;
mod history;
mod icons;
mod link;
mod map_theme;
mod panels;
mod render;
mod state;
mod theme;
mod timeline;

pub(crate) use generate::{
    FlatMap, flat_map, flush, generate_hex_steps, generate_steps, regenerate, regenerate_when_due,
    schedule, select,
};
pub(crate) use render::{
    hex_extent, minimap, overlays, progress, render_city, render_dungeon, render_hex_maze,
    render_maze,
};
pub(crate) use state::MyApp;

/// Opens the app in a native window.
#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    eframe::run_native(
        "amaze",
        eframe::NativeOptions::default(),
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
            Ok(Box::new(MyApp::from_link(
                &cc.egui_ctx,
                link::initial().as_deref(),
            )))
        }),
    )
}

/// Returns the web options: WebGL only. Chrome's WebGPU on Linux fails to share the
/// canvas texture with Vulkan on some drivers and never shows a frame, and WebGL draws
/// everything this app needs.
#[cfg(target_arch = "wasm32")]
fn web_options() -> eframe::WebOptions {
    let mut options = eframe::WebOptions::default();
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup {
        setup.instance_descriptor.backends = eframe::wgpu::Backends::GL;
    }

    options
}

/// Starts the app on the page's `amaze-canvas` and removes the loading screen once it runs.
#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast as _;

    wasm_bindgen_futures::spawn_local(async {
        let document = eframe::web_sys::window()
            .and_then(|window| window.document())
            .expect("the page has a document");
        let canvas = document
            .get_element_by_id("amaze-canvas")
            .expect("index.html has the amaze-canvas element")
            .dyn_into::<eframe::web_sys::HtmlCanvasElement>()
            .expect("amaze-canvas is a canvas");
        let started = eframe::WebRunner::new()
            .start(
                canvas,
                web_options(),
                Box::new(|cc| {
                    theme::install(&cc.egui_ctx);
                    Ok(Box::new(MyApp::from_link(
                        &cc.egui_ctx,
                        link::initial().as_deref(),
                    )))
                }),
            )
            .await;

        if let Some(loading) = document.get_element_by_id("loading") {
            match started {
                Ok(()) => loading.remove(),
                // Text, not HTML: the error comes from the browser and the GPU adapter.
                Err(error) => loading.set_text_content(Some(&format!(
                    "The app could not start: {error:?}. Reload the page, or try another browser."
                ))),
            }
        }
    });
}
