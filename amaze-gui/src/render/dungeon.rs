//! Rendering tile dungeons, with start, end and solution.

use amaze::dungeon::{TileType, solve_bfs};
use amaze::preamble::*;
use eframe::{egui, epaint::Color32};

use crate::*;

pub(crate) fn render_dungeon(ui: &mut egui::Ui, app: &mut MyApp, ctx: &egui::Context) {
    let dungeon = app.dungeon.lock().unwrap();
    let base_cell_size = 30.0;
    let cell_size = base_cell_size * app.zoom;
    let total_dungeon_width = dungeon.width() as f32 * cell_size;
    let total_dungeon_height = dungeon.height() as f32 * cell_size;

    let available_size = ui.available_size();
    let (response, painter) = ui.allocate_painter(available_size, egui::Sense::hover());
    let available_rect = response.rect;

    if app.auto_fit_pending {
        app.zoom = fit_zoom_to_tiles(dungeon.width(), dungeon.height(), available_size);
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
    let dungeon_top_left = egui::pos2(
        center.x - total_dungeon_width / 2.0 + app.pan.x,
        center.y - total_dungeon_height / 2.0 + app.pan.y,
    );

    let hover_pos = ctx
        .input(|i| i.pointer.hover_pos())
        .filter(|p| app.canvas.contains(*p));
    let hovered_coord: Option<GridCoord2D> = hover_pos.and_then(|mouse_pos| {
        if mouse_pos.x >= dungeon_top_left.x
            && mouse_pos.x < dungeon_top_left.x + total_dungeon_width
            && mouse_pos.y >= dungeon_top_left.y
            && mouse_pos.y < dungeon_top_left.y + total_dungeon_height
        {
            let hx = ((mouse_pos.x - dungeon_top_left.x) / cell_size).floor() as usize;
            let hy = ((mouse_pos.y - dungeon_top_left.y) / cell_size).floor() as usize;
            if hx < dungeon.width() && hy < dungeon.height() {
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
        // Only allow clicking on floor tiles
        if dungeon.get(clicked) == Some(TileType::Floor) {
            if app.start_cell.is_none() || app.end_cell.is_some() {
                app.start_cell = Some(clicked);
                app.end_cell = None;
            } else {
                app.end_cell = Some(clicked);
            }
        }
    }

    let solution = if let (Some(start), Some(end)) = (app.start_cell, app.end_cell) {
        let passability = PassabilityGrid::from(&*dungeon);
        solve_bfs(&passability, start, end)
    } else {
        None
    };

    for y in 0..dungeon.height() {
        for x in 0..dungeon.width() {
            let coord = GridCoord2D::new(x, y);
            let tile = dungeon.get(coord).expect("grid cell exists");

            let top_left = egui::pos2(
                x as f32 * cell_size + dungeon_top_left.x,
                y as f32 * cell_size + dungeon_top_left.y,
            );
            let bottom_right = egui::pos2(
                (x as f32 + 1.0) * cell_size + dungeon_top_left.x,
                (y as f32 + 1.0) * cell_size + dungeon_top_left.y,
            );

            let is_exit = dungeon.exit() == Some(coord);
            let is_in_solution = solution
                .as_ref()
                .is_some_and(|path| path.cells().contains(&coord));

            let fill_color = match tile {
                TileType::Wall => Color32::from_rgb(40, 40, 40),
                TileType::Floor => {
                    if Some(coord) == app.start_cell {
                        Color32::from_rgb(255, 200, 200)
                    } else if Some(coord) == app.end_cell {
                        Color32::from_rgb(200, 200, 255)
                    } else if is_exit {
                        Color32::from_rgb(255, 215, 0) // Gold for exit
                    } else if is_in_solution {
                        Color32::from_rgb(180, 230, 180)
                    } else if hovered_coord.is_some_and(|c| c == coord) {
                        Color32::from_rgb(255, 255, 200)
                    } else {
                        Color32::from_rgb(220, 220, 200) // Light tan for floor
                    }
                }
                TileType::Empty => Color32::from_rgb(10, 10, 10), // Almost black
                TileType::Water => Color32::from_rgb(60, 110, 170),
            };

            painter.rect_filled(
                egui::Rect::from_min_max(top_left, bottom_right),
                0.0,
                fill_color,
            );
        }
    }
}

/// Returns the zoom at which a `width × height` tile map fills `available_size`, less
/// some padding.
pub(crate) fn fit_zoom_to_tiles(width: usize, height: usize, available_size: egui::Vec2) -> f32 {
    let base_cell_size = 30.0;
    let dungeon_w = (width as f32) * base_cell_size;
    let dungeon_h = (height as f32) * base_cell_size;
    if dungeon_w <= 0.0 || dungeon_h <= 0.0 {
        return 1.0;
    }

    let padding = 24.0;
    let fit_w = (available_size.x - padding).max(32.0) / dungeon_w;
    let fit_h = (available_size.y - padding).max(32.0) / dungeon_h;
    fit_w.min(fit_h).clamp(0.1, 5.0)
}
