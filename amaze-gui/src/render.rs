//! Canvas renderers, one per grid kind, and what they share: culling, cached map
//! textures and the cached route between the picked cells.
//!
//! Tile maps draw as one nearest-filtered texture with one texel per tile, so their cost
//! does not grow with the map. Mazes draw only the visible cells as one mesh, and fall
//! back to a texture once cells are too small to show walls.

mod city;
mod dungeon;
#[cfg(feature = "generators-hex")]
mod hex;
mod maze;
mod minimap;
mod overlay;

use std::ops::Range;

use eframe::egui::{self, Color32, ColorImage, Mesh, Pos2, TextureHandle, TextureOptions};

use crate::camera::Camera;
use crate::map_theme::MapPalette;

pub(crate) use city::{draw_tiles as city_image, render_city};
pub(crate) use dungeon::{draw_tiles as dungeon_image, render_dungeon};
#[cfg(feature = "generators-hex")]
pub(crate) use hex::{hex_extent, render_hex_maze};
pub(crate) use maze::{draw_blocks as maze_image, render_maze};
pub(crate) use minimap::{Thumbnail, minimap};
pub(crate) use overlay::{AnalysisCache, Overlays, overlays};

/// Returns the columns and rows of a `width × height` grid of unit cells that the camera
/// shows, clamped to the grid.
pub(crate) fn visible_cells(
    camera: &Camera,
    width: usize,
    height: usize,
) -> (Range<usize>, Range<usize>) {
    let world = camera.visible_world();
    let span = |min: f32, max: f32, len: usize| {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to the grid, which is far below f32 precision"
        )]
        let range =
            (min.floor().max(0.0) as usize).min(len)..(max.ceil().max(0.0) as usize).min(len);
        range
    };

    (
        span(world.min.x, world.max.x, width),
        span(world.min.y, world.max.y, height),
    )
}

/// Returns the grid cell under the screen point `pointer`, if it is on the grid.
pub(crate) fn cell_at(
    camera: &Camera,
    pointer: Pos2,
    width: usize,
    height: usize,
) -> Option<(usize, usize)> {
    let world = camera.to_world(pointer);
    if world.x < 0.0 || world.y < 0.0 {
        return None;
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "non-negative and checked against the grid below"
    )]
    let (x, y) = (world.x as usize, world.y as usize);
    (x < width && y < height).then_some((x, y))
}

/// Returns the screen rectangle of the unit cell at column `x`, row `y`.
pub(crate) fn cell_rect(camera: &Camera, x: usize, y: usize) -> egui::Rect {
    #[expect(
        clippy::cast_precision_loss,
        reason = "grid sizes are far below f32 precision"
    )]
    let min = Pos2::new(x as f32, y as f32);

    egui::Rect::from_min_max(
        camera.to_screen(min),
        camera.to_screen(min + egui::vec2(1.0, 1.0)),
    )
}

/// Adds a straight segment from `a` to `b`, `width` points wide, to `mesh` as one quad,
/// reaching half its width past both ends so joined segments meet without gaps.
pub(crate) fn add_segment(mesh: &mut Mesh, a: Pos2, b: Pos2, width: f32, color: Color32) {
    let along = (b - a).normalized();
    add_band(
        mesh,
        a - along * (width / 2.0),
        b + along * (width / 2.0),
        width,
        color,
    );
}

/// Adds a band from `a` to `b`, `width` points wide, to `mesh` as one quad that ends flush
/// with its endpoints, so translucent bands do not double up where they join.
fn add_band(mesh: &mut Mesh, a: Pos2, b: Pos2, width: f32, color: Color32) {
    let along = (b - a).normalized();
    let across = along.rot90() * (width / 2.0);
    let base = u32::try_from(mesh.vertices.len()).expect("meshes stay below 4 billion vertices");
    for pos in [a - across, a + across, b + across, b - across] {
        mesh.colored_vertex(pos, color);
    }

    mesh.add_triangle(base, base + 1, base + 2);
    mesh.add_triangle(base, base + 2, base + 3);
}

/// The meshes of a maze: cell fills, the glow under the walls and the walls, painted in
/// that order.
#[derive(Default)]
pub(crate) struct MazeMesh {
    /// Cell fills.
    pub(crate) cells: Mesh,
    /// Wide translucent strokes under the walls, for themes that glow.
    halo: Mesh,
    /// The walls.
    walls: Mesh,
}

impl MazeMesh {
    /// Adds a wall from `a` to `b`, `width` points wide, with the theme's glow under it.
    pub(crate) fn wall(&mut self, a: Pos2, b: Pos2, width: f32, palette: &MapPalette) {
        if let Some(glow) = palette.glow {
            add_band(&mut self.halo, a, b, width * 6.0, glow.gamma_multiply(0.5));
            add_band(&mut self.halo, a, b, width * 3.0, glow);
        }

        add_segment(&mut self.walls, a, b, width, palette.wall);
    }

    /// Paints the cells, the glow and the walls.
    pub(crate) fn paint(self, painter: &egui::Painter) {
        painter.add(self.cells);
        painter.add(self.halo);
        painter.add(self.walls);
    }
}

/// Marks the timeline's progress on the canvas: the frontier in the frontier colour, the
/// last steps as a fading trail and the current cell in the highlighter, pulsing.
pub(crate) fn progress(painter: &egui::Painter, app: &crate::MyApp) {
    let Some(timeline) = &app.timeline else {
        return;
    };

    let palette = crate::theme::Palette::of(painter.ctx().theme());
    let width = timeline.width();
    #[cfg(feature = "generators-hex")]
    let hex = app.choice.is_hex();
    let mark = |cell: usize, colour: Color32| {
        let (x, y) = (cell % width, cell / width);
        #[cfg(feature = "generators-hex")]
        if hex {
            let centre = app.camera.to_screen(hex::centre_of(x, y));
            painter.circle_filled(centre, app.camera.scale() * 0.4, colour);
            return;
        }

        painter.rect_filled(cell_rect(&app.camera, x, y), 0.0, colour);
    };

    for cell in timeline.frontier() {
        mark(cell, palette.frontier.gamma_multiply(0.35));
    }

    let trail = timeline.trail();
    #[expect(clippy::cast_precision_loss, reason = "the trail is short")]
    let fade = |age: usize| 0.7 * (1.0 - age as f32 / crate::timeline::TRAIL as f32);
    for (age, &cell) in trail.iter().enumerate().rev() {
        mark(cell, palette.frontier.gamma_multiply(fade(age)));
    }

    if let Some(cell) = timeline.current() {
        #[expect(clippy::cast_possible_truncation, reason = "a pulse phase")]
        let phase = (painter.ctx().input(|i| i.time) * 6.0).sin() as f32;
        mark(
            cell,
            palette.highlighter.gamma_multiply(0.75 + 0.25 * phase),
        );
    }
}

/// Returns the map on the canvas as the image its renderer draws when zoomed out: a texel
/// per tile, or per maze cell, wall and corner. Hex mazes have none.
pub(crate) fn map_image(app: &crate::MyApp) -> Option<ColorImage> {
    use crate::state::Mode;

    let palette = app.map_theme.palette();
    match app.mode {
        #[cfg(feature = "generators-hex")]
        Mode::Maze if app.choice.is_hex() => None,
        Mode::Maze => Some(maze::draw_blocks(&app.maze.lock().unwrap(), palette)),
        Mode::Dungeon => Some(dungeon::draw_tiles(&app.dungeon.lock().unwrap(), palette)),
        Mode::City => Some(city::draw_tiles(&app.city, palette)),
    }
}

/// Makes `clicked` the start when none is picked or both are, and the goal otherwise.
pub(crate) fn pick<T>(start: &mut Option<T>, goal: &mut Option<T>, clicked: T) {
    if start.is_none() || goal.is_some() {
        *start = Some(clicked);
        *goal = None;
    } else {
        *goal = Some(clicked);
    }
}

/// Sampling of map textures: crisp tiles when zoomed in, averaged when a texel is
/// smaller than a pixel, which avoids moiré on large mazes.
pub(crate) const FILTER: TextureOptions = TextureOptions {
    magnification: egui::TextureFilter::Nearest,
    minification: egui::TextureFilter::Linear,
    ..TextureOptions::NEAREST
};

/// A map drawn into a texture, rebuilt only when the map changes.
#[derive(Default)]
pub(crate) struct MapTexture {
    /// The map version the texture shows, and the texture.
    cached: Option<(u64, TextureHandle)>,
}

impl MapTexture {
    /// Returns the texture of map `version`, drawing it with `draw` if the cached one is
    /// older.
    pub(crate) fn get(
        &mut self,
        ctx: &egui::Context,
        version: u64,
        draw: impl FnOnce() -> ColorImage,
    ) -> &TextureHandle {
        match &mut self.cached {
            Some((cached, handle)) if *cached == version => {}
            Some((cached, handle)) => {
                handle.set(draw(), FILTER);
                *cached = version;
            }
            None => {
                let handle = ctx.load_texture("map", draw(), FILTER);
                self.cached = Some((version, handle));
            }
        }

        &self.cached.as_ref().expect("filled above").1
    }
}

/// The cells on the path between the picked start and goal, solved once per map version
/// and pair of picks rather than every frame.
#[derive(Default)]
pub(crate) struct RouteCache {
    /// Map version, start index and goal index of the cached route.
    key: Option<(u64, usize, usize)>,
    /// Whether each cell, by index, is on the route.
    on_route: Vec<bool>,
    /// The route's cells by index, from start to goal.
    cells: Vec<usize>,
}

impl RouteCache {
    /// Returns the route for `key`, solving it with `solve` when the key changed. `solve`
    /// returns cell indices below `len`, or nothing when the goal is unreachable.
    pub(crate) fn get(
        &mut self,
        key: (u64, usize, usize),
        len: usize,
        solve: impl FnOnce() -> Vec<usize>,
    ) -> &Self {
        if self.key != Some(key) {
            self.cells = solve();
            self.on_route = vec![false; len];
            for &cell in &self.cells {
                if let Some(slot) = self.on_route.get_mut(cell) {
                    *slot = true;
                }
            }

            self.key = Some(key);
        }

        self
    }

    /// Returns whether the cell with index `cell` is on the route.
    pub(crate) fn contains(&self, cell: usize) -> bool {
        self.on_route.get(cell).copied().unwrap_or(false)
    }

    /// Returns the route's cell indices.
    pub(crate) fn cells(&self) -> &[usize] {
        &self.cells
    }
}
