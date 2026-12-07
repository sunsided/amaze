//! Rendering square mazes, with start, end and solution.

use amaze::preamble::*;
use eframe::{egui, epaint::Color32};

use crate::*;

pub(crate) fn render_maze(ui: &mut egui::Ui, app: &mut MyApp, ctx: &egui::Context) {
    let maze = app.maze.lock().unwrap();
    let base_cell_size = 30.0;
    let cell_size = base_cell_size * app.zoom;
    let total_maze_width = maze.width() as f32 * cell_size;
    let total_maze_height = maze.height() as f32 * cell_size;

    let available_size = ui.available_size();
    let (response, painter) = ui.allocate_painter(available_size, egui::Sense::hover());
    let available_rect = response.rect;

    if app.auto_fit_pending {
        app.zoom = fit_zoom_to_available(&maze, available_size);
        app.auto_fit_pending = false;
    }

    if let Some(old_size) = app.prev_available_size
        && old_size != available_size
    {
        let delta = available_size - old_size;
        app.pan += delta / 2.0;
    }
    app.prev_available_size = Some(available_size);

    let center = available_rect.center();
    let maze_top_left = egui::pos2(
        center.x - total_maze_width / 2.0 + app.pan.x,
        center.y - total_maze_height / 2.0 + app.pan.y,
    );

    let hover_pos = ctx
        .input(|i| i.pointer.hover_pos())
        .filter(|p| app.canvas.contains(*p));
    let hovered_coord: Option<GridCoord2D> = hover_pos.and_then(|mouse_pos| {
        if mouse_pos.x >= maze_top_left.x
            && mouse_pos.x < maze_top_left.x + total_maze_width
            && mouse_pos.y >= maze_top_left.y
            && mouse_pos.y < maze_top_left.y + total_maze_height
        {
            let hx = ((mouse_pos.x - maze_top_left.x) / cell_size).floor() as usize;
            let hy = ((mouse_pos.y - maze_top_left.y) / cell_size).floor() as usize;
            if hx < maze.width() && hy < maze.height() {
                Some(GridCoord2D::new(hx, hy))
            } else {
                None
            }
        } else {
            None
        }
    });

    if ctx.input(|i| i.pointer.any_click())
        && let Some(clicked) = hovered_coord
    {
        if app.start_cell.is_none() || app.end_cell.is_some() {
            app.start_cell = Some(clicked);
            app.end_cell = None;
        } else {
            app.end_cell = Some(clicked);
        }
    }

    let solution = if let (Some(start), Some(end)) = (app.start_cell, app.end_cell) {
        BfsSolver.solve(&maze, start, end)
    } else {
        None
    };

    for y in 0..maze.height() {
        for x in 0..maze.width() {
            let coord = GridCoord2D::new(x, y);
            let wall = maze.get(coord).expect("grid cell exists");

            let top_left = egui::pos2(
                x as f32 * cell_size + maze_top_left.x,
                y as f32 * cell_size + maze_top_left.y,
            );
            let top_right = egui::pos2(
                (x as f32 + 1.0) * cell_size + maze_top_left.x,
                y as f32 * cell_size + maze_top_left.y,
            );
            let bottom_left = egui::pos2(
                x as f32 * cell_size + maze_top_left.x,
                (y as f32 + 1.0) * cell_size + maze_top_left.y,
            );
            let bottom_right = egui::pos2(
                (x as f32 + 1.0) * cell_size + maze_top_left.x,
                (y as f32 + 1.0) * cell_size + maze_top_left.y,
            );

            let is_in_solution = solution
                .as_ref()
                .is_some_and(|path| path.cells().contains(&coord));

            let fill_color = if Some(coord) == app.start_cell {
                Color32::from_rgb(255, 200, 200)
            } else if Some(coord) == app.end_cell {
                Color32::from_rgb(200, 200, 255)
            } else if is_in_solution {
                Color32::from_rgb(180, 230, 180)
            } else if hovered_coord.is_some_and(|c| c == coord) {
                Color32::from_rgb(255, 255, 200)
            } else if (x + y) % 2 == 0 {
                Color32::from_rgb(240, 240, 240)
            } else {
                Color32::from_rgb(220, 220, 220)
            };

            painter.rect_filled(
                egui::Rect::from_min_max(top_left, bottom_right),
                0.0,
                fill_color,
            );

            if wall.contains(Direction4::NORTH) {
                painter.line_segment(
                    [top_left, top_right],
                    egui::Stroke::new(2.0_f32, Color32::BLACK),
                );
            }
            if wall.contains(Direction4::SOUTH) {
                painter.line_segment(
                    [bottom_left, bottom_right],
                    egui::Stroke::new(2.0_f32, Color32::BLACK),
                );
            }
            if wall.contains(Direction4::EAST) {
                painter.line_segment(
                    [top_right, bottom_right],
                    egui::Stroke::new(2.0_f32, Color32::BLACK),
                );
            }
            if wall.contains(Direction4::WEST) {
                painter.line_segment(
                    [top_left, bottom_left],
                    egui::Stroke::new(2.0_f32, Color32::BLACK),
                );
            }
        }
    }
}

pub(crate) fn fit_zoom_to_available(maze: &Wall4Grid, available_size: egui::Vec2) -> f32 {
    let base_cell_size = 30.0;
    let maze_w = (maze.width() as f32) * base_cell_size;
    let maze_h = (maze.height() as f32) * base_cell_size;
    if maze_w <= 0.0 || maze_h <= 0.0 {
        return 1.0;
    }

    let padding = 24.0;
    let fit_w = (available_size.x - padding).max(32.0) / maze_w;
    let fit_h = (available_size.y - padding).max(32.0) / maze_h;
    fit_w.min(fit_h).clamp(0.1, 5.0)
}
