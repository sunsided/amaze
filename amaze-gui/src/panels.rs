//! The side panels: mode, algorithm, size and seed controls.

use amaze::dungeon::{DungeonType, solve_bfs};
use amaze::preamble::*;
use eframe::{egui, epaint::Color32};
use rand::RngExt;

use crate::*;

/// Draws the controls panel's contents and applies their changes to `app`.
pub(crate) fn controls(app: &mut MyApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.heading("Controls");
        ui.with_layout(
            egui::Layout::right_to_left(egui::Align::Center),
            theme_switch,
        );
    });

    ui.label("Mode:");
    let previous_mode = app.mode;
    egui::ComboBox::from_id_salt("mode")
        .selected_text(match app.mode {
            Mode::Maze => "Maze",
            Mode::Dungeon => "Dungeon",
        })
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut app.mode, Mode::Maze, "Maze");
            ui.selectable_value(&mut app.mode, Mode::Dungeon, "Dungeon");
        });

    if previous_mode != app.mode {
        // Save current dimensions to the previous mode
        match previous_mode {
            Mode::Maze => {
                app.maze_width = app.width;
                app.maze_height = app.height;
            }
            Mode::Dungeon => {
                app.dungeon_width = app.width;
                app.dungeon_height = app.height;
            }
        }
        // Restore dimensions for the new mode
        match app.mode {
            Mode::Maze => {
                app.width = app.maze_width;
                app.height = app.maze_height;
            }
            Mode::Dungeon => {
                app.width = app.dungeon_width;
                app.height = app.dungeon_height;
            }
        }
        app.auto_fit_pending = true;
        app.start_cell = None;
        app.end_cell = None;
        #[cfg(feature = "generators-hex")]
        {
            app.hex_start_cell = None;
            app.hex_end_cell = None;
        }
        // Regenerate content for the new mode
        match app.mode {
            Mode::Maze => regenerate_maze(app),
            Mode::Dungeon => regenerate_dungeon(app),
        }
    }

    ui.separator();

    if app.mode == Mode::Maze {
        ui.label("Algorithm:");
        let previous_algorithm = app.algorithm;
        egui::ComboBox::from_id_salt("algorithm")
            .selected_text(app.algorithm.as_str())
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut app.algorithm,
                    AlgorithmChoice::RecursiveBacktracker,
                    AlgorithmChoice::RecursiveBacktracker.as_str(),
                );
                ui.selectable_value(
                    &mut app.algorithm,
                    AlgorithmChoice::GrowingTree,
                    AlgorithmChoice::GrowingTree.as_str(),
                );
                ui.selectable_value(
                    &mut app.algorithm,
                    AlgorithmChoice::Kruskal,
                    AlgorithmChoice::Kruskal.as_str(),
                );
                ui.selectable_value(
                    &mut app.algorithm,
                    AlgorithmChoice::Eller,
                    AlgorithmChoice::Eller.as_str(),
                );
                ui.selectable_value(
                    &mut app.algorithm,
                    AlgorithmChoice::Wilson,
                    AlgorithmChoice::Wilson.as_str(),
                );
                ui.selectable_value(
                    &mut app.algorithm,
                    AlgorithmChoice::HuntAndKill,
                    AlgorithmChoice::HuntAndKill.as_str(),
                );
                ui.selectable_value(
                    &mut app.algorithm,
                    AlgorithmChoice::Sidewinder,
                    AlgorithmChoice::Sidewinder.as_str(),
                );
                ui.selectable_value(
                    &mut app.algorithm,
                    AlgorithmChoice::BinaryTree,
                    AlgorithmChoice::BinaryTree.as_str(),
                );
                ui.selectable_value(
                    &mut app.algorithm,
                    AlgorithmChoice::Prim,
                    AlgorithmChoice::Prim.as_str(),
                );
                #[cfg(feature = "generators-hex")]
                ui.selectable_value(
                    &mut app.algorithm,
                    AlgorithmChoice::RecursiveBacktracker6,
                    AlgorithmChoice::RecursiveBacktracker6.as_str(),
                );
                #[cfg(feature = "generators-hex")]
                ui.selectable_value(
                    &mut app.algorithm,
                    AlgorithmChoice::GrowingTree6,
                    AlgorithmChoice::GrowingTree6.as_str(),
                );
                #[cfg(feature = "generators-hex")]
                ui.selectable_value(
                    &mut app.algorithm,
                    AlgorithmChoice::AldousBroder6,
                    AlgorithmChoice::AldousBroder6.as_str(),
                );
            });

        if previous_algorithm != app.algorithm {
            regenerate_maze(app);
        }
    } else {
        ui.label("Dungeon Type:");
        let previous_dungeon_type = app.dungeon_type;
        egui::ComboBox::from_id_salt("dungeon_type")
            .selected_text(match app.dungeon_type {
                DungeonType::Caverns => "Caverns",
                DungeonType::Rooms => "Rooms",
                DungeonType::Winding => "Winding",
                DungeonType::Chambers => "Chambers",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut app.dungeon_type, DungeonType::Caverns, "Caverns");
                ui.selectable_value(&mut app.dungeon_type, DungeonType::Rooms, "Rooms");
                ui.selectable_value(&mut app.dungeon_type, DungeonType::Winding, "Winding");
                ui.selectable_value(&mut app.dungeon_type, DungeonType::Chambers, "Chambers");
            });

        if previous_dungeon_type != app.dungeon_type {
            regenerate_dungeon(app);
        }

        ui.label("Floor Tiles:");
        if ui
            .add(
                egui::DragValue::new(&mut app.floor_count)
                    .range(50..=5000)
                    .speed(5.0),
            )
            .changed()
        {
            regenerate_dungeon(app);
        }

        if app.dungeon_type == DungeonType::Rooms || app.dungeon_type == DungeonType::Winding {
            ui.label("Long Walk Min:");
            if ui
                .add(
                    egui::DragValue::new(&mut app.long_walk_min)
                        .range(1..=50)
                        .speed(1.0),
                )
                .changed()
            {
                // Ensure max > min
                if app.long_walk_max <= app.long_walk_min {
                    app.long_walk_max = app.long_walk_min + 1;
                }
                regenerate_dungeon(app);
            }

            ui.label("Long Walk Max:");
            if ui
                .add(
                    egui::DragValue::new(&mut app.long_walk_max)
                        .range(2..=100)
                        .speed(1.0),
                )
                .changed()
            {
                // Ensure max > min
                if app.long_walk_max <= app.long_walk_min {
                    app.long_walk_min = app.long_walk_max - 1;
                }
                regenerate_dungeon(app);
            }
        }

        if app.dungeon_type == DungeonType::Winding {
            ui.label("Winding Probability (%):");
            if ui
                .add(egui::Slider::new(&mut app.winding_probability, 0..=99))
                .changed()
            {
                regenerate_dungeon(app);
            }
        }
    }

    ui.separator();

    ui.label("Seed");
    ui.horizontal(|ui| {
        let seed_response = ui.add(
            egui::TextEdit::singleline(&mut app.seed_input)
                .hint_text("Any whole number")
                .desired_width(150.0),
        );
        if ui
            .button(format!("{} New seed", crate::icons::DICE_FIVE))
            .clicked()
        {
            let new_seed = rand::rng().random_range(0..1_000_000u64);
            app.seed = new_seed;
            app.seed_input = new_seed.to_string();
            if app.mode == Mode::Maze {
                regenerate_maze(app);
            } else {
                regenerate_dungeon(app);
            }
        }
        if seed_response.changed() {
            if let Ok(seed) = app.seed_input.parse::<u64>() {
                if seed != app.seed {
                    app.seed = seed;
                    if app.mode == Mode::Maze {
                        regenerate_maze(app);
                    } else {
                        regenerate_dungeon(app);
                    }
                }
            } else {
                ui.label(
                    egui::RichText::new("Invalid seed! Please enter a valid u64 number.")
                        .color(Color32::RED),
                );
            }
        }
    });

    ui.label("Width:");
    if ui
        .add(
            egui::DragValue::new(&mut app.width)
                .range(5..=200)
                .clamp_existing_to_range(false)
                .speed(1.0),
        )
        .changed()
    {
        match app.mode {
            Mode::Maze => {
                app.maze_width = app.width;
                regenerate_maze(app);
            }
            Mode::Dungeon => {
                app.dungeon_width = app.width;
                regenerate_dungeon(app);
            }
        }
    }

    ui.label("Height:");
    if ui
        .add(
            egui::DragValue::new(&mut app.height)
                .range(5..=200)
                .clamp_existing_to_range(false)
                .speed(1.0),
        )
        .changed()
    {
        match app.mode {
            Mode::Maze => {
                app.maze_height = app.height;
                regenerate_maze(app);
            }
            Mode::Dungeon => {
                app.dungeon_height = app.height;
                regenerate_dungeon(app);
            }
        }
    }

    ui.separator();
    if app.mode == Mode::Maze
        && ui
            .button(format!("{} Animate generation", crate::icons::PLAY))
            .clicked()
    {
        #[cfg(feature = "generators-hex")]
        if app.algorithm.is_hex() {
            app.hex_animation_steps =
                generate_hex_steps(app.algorithm, app.seed, app.width, app.height);
            app.animation_steps.clear();
            app.animation_index = 0;
            app.is_animating = true;
            let mut lock = app.hex_maze.lock().unwrap();
            *lock = Some(Wall6Grid::new(app.width, app.height));
        } else {
            app.animation_steps = generate_steps(app.algorithm, app.seed, app.width, app.height);
            app.animation_index = 0;
            app.is_animating = true;
            let mut lock = app.maze.lock().unwrap();
            *lock = Wall4Grid::new(app.width, app.height);
        }
        #[cfg(not(feature = "generators-hex"))]
        {
            app.animation_steps = generate_steps(app.algorithm, app.seed, app.width, app.height);
            app.animation_index = 0;
            app.is_animating = true;
            let mut lock = app.maze.lock().unwrap();
            *lock = Wall4Grid::new(app.width, app.height);
        }
    }

    if ui
        .button(format!("{} Reset view", crate::icons::CORNERS_OUT))
        .clicked()
    {
        app.auto_fit_pending = true;
        app.pan = egui::Vec2::new(0.0, 0.0);
        app.start_cell = None;
        app.end_cell = None;
        #[cfg(feature = "generators-hex")]
        {
            app.hex_start_cell = None;
            app.hex_end_cell = None;
        }
    }

    if let (Some(start), Some(end)) = (app.start_cell, app.end_cell) {
        if app.mode == Mode::Maze {
            let maze = app.maze.lock().unwrap();
            let has_path = BfsSolver.solve(&maze, start, end).is_some();
            ui.label(format!("Path ready: {has_path}"));
        } else {
            let dungeon = app.dungeon.lock().unwrap();
            let passability = PassabilityGrid::from(&*dungeon);
            let has_path = solve_bfs(&passability, start, end).is_some();
            ui.label(format!("Path ready: {has_path}"));
        }
    }

    ui.separator();
    ui.label("Middle mouse: pan");
    ui.label("Mouse wheel: zoom");
    ui.label("Click: set start/end cells");
}

/// Draws the light and dark mode switch: a sun in dark mode, a moon in light mode.
fn theme_switch(ui: &mut egui::Ui) {
    let dark = ui.ctx().theme() == egui::Theme::Dark;
    let (icon, hint, next) = if dark {
        (
            crate::icons::SUN,
            "Switch to light mode",
            egui::Theme::Light,
        )
    } else {
        (crate::icons::MOON, "Switch to dark mode", egui::Theme::Dark)
    };
    if ui.button(icon).on_hover_text(hint).clicked() {
        ui.ctx().set_theme(next);
    }
}
