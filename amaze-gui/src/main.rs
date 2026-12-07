//! The amaze GUI: generate, animate and explore mazes and dungeons.
//!
//! Natively, the first argument may be a link fragment copied from the app, such as
//! `'#g=bsp&seed=7&w=80&h=50'`, to open that map.

mod animation;
mod app;
mod generate;
mod icons;
mod input;
mod link;
mod panels;
mod render;
mod state;
mod theme;

pub(crate) use animation::tick_animation;
pub(crate) use generate::*;
pub(crate) use input::handle_panning_zooming;
pub(crate) use render::*;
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
                eframe::WebOptions::default(),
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
