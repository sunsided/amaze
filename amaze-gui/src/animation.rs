//! Advancing the generation animation one frame at a time.

use amaze::generators::GenerationStep;
#[cfg(feature = "generators-hex")]
use amaze::generators::HexGenerationStep;

use crate::*;

/// Replays the next few recorded carving steps on the maze and marks the map changed.
pub(crate) fn tick_animation(app: &mut MyApp) {
    if !app.is_animating {
        return;
    }

    app.map_version += 1;

    #[cfg(feature = "generators-hex")]
    if !app.hex_animation_steps.is_empty() {
        let mut lock = app.hex_maze.lock().unwrap();
        let Some(maze) = lock.as_mut() else {
            app.is_animating = false;
            return;
        };
        let mut processed = 0usize;
        while app.animation_index < app.hex_animation_steps.len() && processed < 8 {
            match app.hex_animation_steps[app.animation_index] {
                HexGenerationStep::Carve { from, to } => maze.remove_wall_between(from, to),
                HexGenerationStep::Complete => {
                    app.is_animating = false;
                    break;
                }
                _ => {}
            }
            app.animation_index += 1;
            processed += 1;
        }

        if app.animation_index >= app.hex_animation_steps.len() {
            app.is_animating = false;
        }
        return;
    }

    let mut maze = app.maze.lock().unwrap();
    let mut processed = 0usize;
    while app.animation_index < app.animation_steps.len() && processed < 8 {
        match app.animation_steps[app.animation_index] {
            GenerationStep::Carve { from, to } => maze.remove_wall_between(from, to),
            GenerationStep::Complete => {
                app.is_animating = false;
                break;
            }
            _ => {}
        }
        app.animation_index += 1;
        processed += 1;
    }

    if app.animation_index >= app.animation_steps.len() {
        app.is_animating = false;
    }
}
