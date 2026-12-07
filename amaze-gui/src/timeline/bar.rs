//! The timeline bar under the canvas: transport buttons, the scrubber, speed and loop.
//!
//! Keys: Space plays and pauses, the left and right arrows step, Home and End jump to the
//! first step and the finished map.

use eframe::egui;

use super::{Timeline, close, seek};
use crate::{MyApp, icons};

/// Slowest playback, in steps per second.
const MIN_SPEED: f64 = 1.0;

/// Fastest playback, in steps per second.
const MAX_SPEED: f64 = 1_000_000.0;

/// What the user asked the timeline to do this frame.
enum Command {
    /// Show the map after this many steps.
    Seek(usize),
    /// Play or pause.
    Toggle,
    /// End the replay.
    Close,
}

/// Draws the bar of the app's timeline, if one is open, and applies what the user did.
pub(crate) fn bar(app: &mut MyApp, ui: &mut egui::Ui) {
    let Some(timeline) = app.timeline.as_mut() else {
        return;
    };

    let mut commands = keys(ui, timeline);
    ui.horizontal(|ui| {
        commands.extend(transport(ui, timeline));
        commands.extend(scrubber(ui, timeline));
        settings(ui, timeline);
        if ui
            .button(icons::X)
            .on_hover_text("Close the timeline")
            .clicked()
        {
            commands.push(Command::Close);
        }
    });

    for command in commands {
        match command {
            Command::Seek(position) => {
                if let Some(timeline) = app.timeline.as_mut() {
                    timeline.playing = false;
                }

                seek(app, position);
            }
            Command::Toggle => {
                if let Some(timeline) = app.timeline.as_mut() {
                    let at_end = timeline.position() >= timeline.len();
                    timeline.playing = !timeline.playing;
                    if timeline.playing && at_end {
                        seek(app, 0);
                    }
                }
            }
            Command::Close => close(app),
        }
    }
}

/// Returns the commands of the keyboard shortcuts, unless a text field has focus.
fn keys(ui: &egui::Ui, timeline: &Timeline) -> Vec<Command> {
    if ui.ctx().memory(|m| m.focused().is_some()) {
        return Vec::new();
    }

    let position = timeline.position();
    ui.input(|i| {
        let mut commands = Vec::new();
        if i.key_pressed(egui::Key::Space) {
            commands.push(Command::Toggle);
        }

        if i.key_pressed(egui::Key::ArrowLeft) {
            commands.push(Command::Seek(position.saturating_sub(1)));
        }

        if i.key_pressed(egui::Key::ArrowRight) {
            commands.push(Command::Seek(position + 1));
        }

        if i.key_pressed(egui::Key::Home) {
            commands.push(Command::Seek(0));
        }

        if i.key_pressed(egui::Key::End) {
            commands.push(Command::Seek(timeline.len()));
        }

        commands
    })
}

/// Draws first, back, play or pause, forward and last; returns what was pressed.
fn transport(ui: &mut egui::Ui, timeline: &Timeline) -> Vec<Command> {
    let position = timeline.position();
    let play = if timeline.playing {
        (icons::PAUSE, "Pause (Space)")
    } else {
        (icons::PLAY, "Play (Space)")
    };
    let buttons = [
        (icons::SKIP_BACK, "First step (Home)", Some(0)),
        (
            icons::CARET_LEFT,
            "Step back (Left)",
            Some(position.saturating_sub(1)),
        ),
        (play.0, play.1, None),
        (icons::CARET_RIGHT, "Step ahead (Right)", Some(position + 1)),
        (
            icons::SKIP_FORWARD,
            "Finished map (End)",
            Some(timeline.len()),
        ),
    ];

    let mut commands = Vec::new();
    for (icon, hint, target) in buttons {
        if ui.button(icon).on_hover_text(hint).clicked() {
            commands.push(target.map_or(Command::Toggle, Command::Seek));
        }
    }

    commands
}

/// Draws the scrubber and the step counter; returns a seek when the user dragged it.
fn scrubber(ui: &mut egui::Ui, timeline: &Timeline) -> Option<Command> {
    let mut position = timeline.position();
    let width = (ui.available_width() - 360.0).max(120.0);
    ui.spacing_mut().slider_width = width;
    let response = ui.add(
        egui::Slider::new(&mut position, 0..=timeline.len())
            .show_value(false)
            .trailing_fill(true),
    );
    ui.label(
        egui::RichText::new(format!("{position} / {}", timeline.len()))
            .monospace()
            .weak(),
    )
    .on_hover_text(match timeline.kind() {
        "Reveal" => "This generator reports no steps; the map is revealed tile by tile",
        _ => "Steps the generator reported",
    });

    response.changed().then_some(Command::Seek(position))
}

/// Draws the speed and loop controls.
fn settings(ui: &mut egui::Ui, timeline: &mut Timeline) {
    let drag = timeline.speed * 0.02;
    ui.add(
        egui::DragValue::new(&mut timeline.speed)
            .range(MIN_SPEED..=MAX_SPEED)
            .speed(drag)
            .max_decimals(0)
            .suffix(" steps/s"),
    )
    .on_hover_text("Playback speed; drag to change");
    ui.toggle_value(&mut timeline.looping, icons::REPEAT)
        .on_hover_text("Start over after the last step");
}
