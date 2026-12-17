//! Scalable vector drawings of mazes on any [`Topology`] and of tile maps.
//!
//! Mazes become one path of their closed walls, read from the topology's cell polygons, so
//! square, hex, triangle, polar and every other planar grid draw the same way. Tile maps
//! become one rectangle per run of equal tiles in a row.

use crate::prelude_alloc::*;
use core::fmt::Write;

use crate::topology::{PassageGrid, Point2, Topology};

/// How an SVG drawing looks.
#[derive(Debug, Clone, PartialEq)]
pub struct SvgStyle {
    /// Size of one world unit (a square cell's side) in SVG user units.
    pub scale: f32,
    /// Margin around the map in SVG user units.
    pub margin: f32,
    /// Width of the walls in SVG user units.
    pub stroke: f32,
    /// Colour of the walls, any CSS colour.
    pub wall: String,
    /// Colour behind the map, any CSS colour; `None` leaves it transparent.
    pub background: Option<String>,
}

impl Default for SvgStyle {
    fn default() -> Self {
        Self {
            scale: 16.0,
            margin: 8.0,
            stroke: 2.0,
            wall: "#1f2a44".to_owned(),
            background: Some("#f7f9fb".to_owned()),
        }
    }
}

/// Draws the closed walls of `grid` as SVG.
///
/// Each wall between two cells is drawn once, and the outer boundary is drawn where a cell
/// has no neighbour. Slots without a planar side, such as portals or stairs, are skipped.
///
/// # Examples
///
/// ```
/// use amaze::renderers::{SvgStyle, passages_svg};
/// use amaze::topology::{PassageGrid, SquareTopology};
///
/// let grid = PassageGrid::new(SquareTopology::new(2, 1));
/// let svg = passages_svg(&grid, &SvgStyle::default());
///
/// assert!(svg.starts_with("<svg"));
/// // Seven sides of two closed squares: the shared wall appears once.
/// assert_eq!(svg.matches('M').count(), 7);
/// ```
#[must_use]
pub fn passages_svg<T: Topology>(grid: &PassageGrid<T>, style: &SvgStyle) -> String {
    let topology = grid.topology();
    let mut walls = Vec::new();
    for cell in topology.cells() {
        for slot in 0..topology.slot_count(cell) {
            let owned = topology.neighbour(cell, slot).is_none_or(|n| n > cell);
            if !owned || grid.is_open(cell, slot) {
                continue;
            }

            if let Some(side) = topology.side(cell, slot) {
                walls.push(side);
            }
        }
    }

    let points = topology.cells().flat_map(|c| topology.cell_polygon(c));
    let Some(bounds) = Bounds::of(points) else {
        return document(style, Bounds::EMPTY, "");
    };

    let at = |p: Point2| bounds.place(p, style);
    let mut path = String::new();
    for (a, b) in walls {
        let (a, b) = (at(a), at(b));
        let _ = write!(path, "M{:.2} {:.2}L{:.2} {:.2}", a.x, a.y, b.x, b.y);
    }

    let body = format!(
        r#"<path d="{path}" fill="none" stroke="{}" stroke-width="{}" stroke-linecap="round"/>"#,
        style.wall, style.stroke
    );

    document(style, bounds, &body)
}

/// Draws a `width × height` tile map as SVG, one unit square per tile coloured by `fill`,
/// any CSS colour, or left out where `fill` returns `None`. Runs of equal tiles in a row
/// share one rectangle.
///
/// # Examples
///
/// ```
/// use amaze::renderers::{SvgStyle, tiles_svg};
///
/// let svg = tiles_svg(3, 1, &SvgStyle::default(), |x, _| (x < 2).then_some("#000"));
///
/// assert_eq!(svg.matches("<rect").count(), 2); // the background and one run
/// ```
#[must_use]
pub fn tiles_svg<C: AsRef<str> + PartialEq>(
    width: usize,
    height: usize,
    style: &SvgStyle,
    fill: impl Fn(usize, usize) -> Option<C>,
) -> String {
    #[expect(
        clippy::cast_precision_loss,
        reason = "map sizes are far below f32 precision"
    )]
    let bounds = Bounds {
        min: Point2::new(0.0, 0.0),
        max: Point2::new(width as f32, height as f32),
    };
    let mut body = String::new();
    for y in 0..height {
        let mut x = 0;
        while x < width {
            let colour = fill(x, y);
            let run = (x + 1..width).take_while(|&n| fill(n, y) == colour).count() + 1;
            if let Some(colour) = colour {
                #[expect(clippy::cast_precision_loss, reason = "map sizes are small")]
                let (corner, far) = (
                    bounds.place(Point2::new(x as f32, y as f32), style),
                    bounds.place(Point2::new((x + run) as f32, (y + 1) as f32), style),
                );
                let _ = write!(
                    body,
                    r#"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" fill="{}"/>"#,
                    corner.x,
                    corner.y,
                    far.x - corner.x,
                    far.y - corner.y,
                    colour.as_ref()
                );
            }

            x += run;
        }
    }

    document(style, bounds, &body)
}

/// The smallest rectangle holding a drawing, in world units.
#[derive(Debug, Clone, Copy)]
struct Bounds {
    /// Upper-left corner.
    min: Point2,
    /// Lower-right corner.
    max: Point2,
}

impl Bounds {
    /// Bounds of nothing, drawn as an empty document of margin only.
    const EMPTY: Self = Self {
        min: Point2::new(0.0, 0.0),
        max: Point2::new(0.0, 0.0),
    };

    /// Returns the bounds of `points`, or `None` when there are none.
    fn of(points: impl IntoIterator<Item = Point2>) -> Option<Self> {
        points.into_iter().fold(None, |bounds, p| {
            Some(bounds.map_or(Self { min: p, max: p }, |b: Self| Self {
                min: Point2::new(b.min.x.min(p.x), b.min.y.min(p.y)),
                max: Point2::new(b.max.x.max(p.x), b.max.y.max(p.y)),
            }))
        })
    }

    /// Returns where the world point `p` lands in the document.
    fn place(self, p: Point2, style: &SvgStyle) -> Point2 {
        Point2::new(
            (p.x - self.min.x) * style.scale + style.margin,
            (p.y - self.min.y) * style.scale + style.margin,
        )
    }

    /// Returns the document's width and height in SVG user units.
    fn size(self, style: &SvgStyle) -> (f32, f32) {
        (
            (self.max.x - self.min.x) * style.scale + 2.0 * style.margin,
            (self.max.y - self.min.y) * style.scale + 2.0 * style.margin,
        )
    }
}

/// Wraps `body` in an SVG document the size of `bounds`, over the style's background.
fn document(style: &SvgStyle, bounds: Bounds, body: &str) -> String {
    let (width, height) = bounds.size(style);
    let background = style
        .background
        .as_ref()
        .map_or_else(String::new, |colour| {
            format!(r#"<rect width="100%" height="100%" fill="{colour}"/>"#)
        });

    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width:.0}" height="{height:.0}" viewBox="0 0 {width:.2} {height:.2}">{background}{body}</svg>"#
    )
}

/// Tests of the SVG output.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::topology::{HexTopology, SquareTopology};

    /// An open passage removes exactly one wall from the drawing.
    #[test]
    fn opening_a_passage_removes_one_wall() {
        let mut grid = PassageGrid::new(SquareTopology::new(3, 3));
        let closed = passages_svg(&grid, &SvgStyle::default())
            .matches('M')
            .count();
        grid.open_passage(0, 1);

        assert_eq!(closed, 24);
        assert_eq!(
            passages_svg(&grid, &SvgStyle::default())
                .matches('M')
                .count(),
            23
        );
    }

    /// Hex grids draw from their polygons like any other topology: a lone hex has six
    /// walls.
    #[test]
    fn a_lone_hex_has_six_walls() {
        let grid = PassageGrid::new(HexTopology::new(1, 1));

        assert_eq!(
            passages_svg(&grid, &SvgStyle::default())
                .matches('M')
                .count(),
            6
        );
    }

    /// The document is sized to the map plus its margins.
    #[test]
    fn documents_fit_the_map() {
        let style = SvgStyle {
            scale: 10.0,
            margin: 5.0,
            ..SvgStyle::default()
        };
        let svg = tiles_svg(4, 2, &style, |_, _| None::<&str>);

        assert!(svg.contains(r#"width="50" height="30""#), "{svg}");
    }
}
