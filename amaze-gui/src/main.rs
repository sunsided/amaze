//! The amaze GUI: generate, animate and explore mazes and dungeons.

mod animation;
mod app;
mod generate;
mod input;
mod panels;
mod render;
mod state;

pub(crate) use animation::tick_animation;
pub(crate) use generate::*;
pub(crate) use input::handle_panning_zooming;
pub(crate) use render::*;
pub(crate) use state::{AlgorithmChoice, Mode, MyApp};

use eframe::NativeOptions;

fn main() {
    let native_options = NativeOptions::default();
    eframe::run_native(
        "Maze Renderer",
        native_options,
        Box::new(|_cc| Ok(Box::new(MyApp::default()))),
    )
    .unwrap();
}
