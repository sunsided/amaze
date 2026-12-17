//! Netpbm images of square mazes: plain-text PPM in colour and PBM in black and white.

use crate::grid_coord_2d::GridCoord2D;
use crate::prelude_alloc::*;
use crate::room4::Wall4;
use crate::wall4_grid::Wall4Grid;
use core::fmt::Write as _;
use core::ops::Index;

/// The Netpbm image format that [`ImageRenderer`] writes.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ImageFormat {
    /// Portable pixmap (colors)
    PPM,
    /// Portable bitmap (black and white)
    PBM,
}

/// Renderer for generating PPM or PBM images from a maze.
pub struct ImageRenderer {
    /// The image format that [`ImageRenderer::render`] writes.
    format: ImageFormat,
    // Optional: Customize colors for PPM
    /// The RGB colour of wall pixels. Only PPM output uses it.
    wall_color: (u8, u8, u8), // RGB for walls
    /// The RGB colour of cell and passage pixels. Only PPM output uses it.
    path_color: (u8, u8, u8), // RGB for paths
}

impl ImageRenderer {
    /// Creates a new `ImageRenderer` with the specified format.
    ///
    /// For PPM, you can optionally specify wall and path colors.
    ///
    /// ## Example
    /// ```
    /// use amaze::renderers::{ImageRenderer, ImageFormat};
    ///
    /// let renderer = ImageRenderer::new(ImageFormat::PPM);
    /// ```
    #[must_use]
    pub fn new(format: ImageFormat) -> Self {
        Self {
            format,
            wall_color: (12, 12, 72),    // Default: (Almost) Black walls
            path_color: (255, 255, 255), // Default: White paths
        }
    }

    /// Sets custom colors for walls and paths (only applicable for PPM).
    ///
    /// ## Example
    /// ```
    /// # use amaze::renderers::{ImageRenderer, ImageFormat};
    /// let mut renderer = ImageRenderer::new(ImageFormat::PPM);
    /// renderer.set_colors((255, 0, 0), (255, 255, 255)); // Red walls, White paths
    /// ```
    pub fn set_colors(&mut self, wall_color: (u8, u8, u8), path_color: (u8, u8, u8)) {
        self.wall_color = wall_color;
        self.path_color = path_color;
    }

    /// Renders the maze into the specified image format.
    ///
    /// Returns the image data as a `String`.
    ///
    /// ## Example
    /// ```rust
    /// use amaze::renderers::{ImageFormat, ImageRenderer};
    /// use amaze::generators::RecursiveBacktracker4;
    ///
    /// let generator = RecursiveBacktracker4::default();
    /// let grid = generator.generate(6, 6);
    /// let renderer = ImageRenderer::new(ImageFormat::PBM);
    /// let image_data = renderer.render(&grid);
    /// assert!(!image_data.is_empty());
    /// ```
    #[must_use]
    pub fn render(&self, grid: &Wall4Grid) -> String {
        match self.format {
            ImageFormat::PPM => self.render_ppm(grid),
            ImageFormat::PBM => Self::render_pbm(grid),
        }
    }

    /// Renders the maze as a PPM image.
    fn render_ppm(&self, grid: &Wall4Grid) -> String {
        let pixels = carve(grid, self.wall_color, self.path_color);
        let mut ppm = format!("P3\n{} {}\n255\n", pixels[0].len(), pixels.len());

        for row in pixels {
            for (i, pixel) in row.iter().enumerate() {
                let _ = write!(ppm, "{} {} {} ", pixel.0, pixel.1, pixel.2);
                // Optional: Add line breaks every 5 pixels for readability
                if i % 5 == 4 {
                    ppm.push('\n');
                }
            }
            ppm.push('\n');
        }

        ppm
    }

    /// Renders the maze as a PBM image.
    fn render_pbm(grid: &Wall4Grid) -> String {
        let pixels = carve(grid, 1, 0);
        let mut pbm = format!("P1\n{} {}\n", pixels[0].len(), pixels.len());

        for row in pixels {
            for pixel in row {
                let _ = write!(pbm, "{pixel} ");
            }
            pbm.push('\n');
        }

        pbm
    }
}

/// Draws `grid` as rows of pixels, two per cell plus a border: `wall` everywhere, with
/// cells and the passages between them carved out as `path`.
fn carve<P: Copy>(grid: &Wall4Grid, wall: P, path: P) -> Vec<Vec<P>> {
    let mut pixels = vec![vec![wall; grid.width() * 2 + 1]; grid.height() * 2 + 1];

    for y in 0..grid.height() {
        for x in 0..grid.width() {
            let cell = GridCoord2D::new(x, y);
            let img_x = x * 2 + 1;
            let img_y = y * 2 + 1;

            pixels[img_y][img_x] = path;

            let walls = grid.index(cell);
            if !walls.contains(Wall4::NORTH) && y > 0 {
                pixels[img_y - 1][img_x] = path;
            }
            if !walls.contains(Wall4::SOUTH) && y < grid.height() - 1 {
                pixels[img_y + 1][img_x] = path;
            }
            if !walls.contains(Wall4::EAST) && x < grid.width() - 1 {
                pixels[img_y][img_x + 1] = path;
            }
            if !walls.contains(Wall4::WEST) && x > 0 {
                pixels[img_y][img_x - 1] = path;
            }
        }
    }

    pixels
}
