//! Gauntlets: one run of wide rooms from start to end, or around a loop.

use crate::prelude_alloc::*;
mod route;
#[cfg(test)]
mod tests;

use super::drunkard::finish;
use super::{DungeonGenerationStep, DungeonGenerationVisitor, DungeonGrid, TileType};
use crate::grid_coord_2d::GridCoord2D;
use crate::grid_rect::GridRect;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use route::Cells;

/// Whether a [`Gauntlet`] ends somewhere or leads back to its start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Course {
    /// From one side of the map to the opposite one, where the exit lies.
    OneWay,
    /// Back to the start, without an exit.
    Loop,
}

/// A gauntlet: rooms strung along a single winding course, with no branches, dead ends or
/// shortcuts.
///
/// A route is laid over a coarse grid of cells and lengthened by random detours. Every cell
/// on it gets a room, some with cut corners, and neighbours along the route are joined by
/// straight passages. The whole course is at least [`Gauntlet::with_width`] tiles wide, and
/// no room side exceeds twice that plus two, so there are neither squeezes nor huge caves.
///
/// # Examples
///
/// ```
/// use amaze::dungeon::{Course, Gauntlet};
///
/// let run = Gauntlet::new(3, Course::OneWay).generate(100, 70);
/// assert!(run.exit().is_some());
///
/// let round = Gauntlet::new(3, Course::Loop).with_width(6).generate(100, 70);
/// assert!(round.exit().is_none());
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gauntlet {
    /// Seed of the random number generator.
    seed: u64,
    /// Whether the course ends or loops.
    course: Course,
    /// Smallest width of the course in tiles, at least 1.
    width: usize,
    /// Share of the free cells that detours try to fill, `0..=1`.
    winding: f64,
}

impl Gauntlet {
    /// Creates a generator of courses at least 5 tiles wide that wind through about 60 % of
    /// the free space.
    #[must_use]
    pub const fn new(seed: u64, course: Course) -> Self {
        Self {
            seed,
            course,
            width: 5,
            winding: 0.6,
        }
    }

    /// Sets the smallest width of the course in tiles; zero counts as one. Maps too small
    /// for two by two rooms of this width get a narrower course.
    #[must_use]
    pub const fn with_width(mut self, width: usize) -> Self {
        self.width = if width == 0 { 1 } else { width };
        self
    }

    /// Sets how much of the free space detours try to fill: 0 gives a short, plain course,
    /// 1 the longest and most winding one. Clamped to `0..=1`.
    ///
    /// # Panics
    ///
    /// Panics when `winding` is NaN.
    #[must_use]
    pub fn with_winding(mut self, winding: f64) -> Self {
        assert!(!winding.is_nan(), "the winding must be a number");
        self.winding = winding.clamp(0.0, 1.0);
        self
    }

    /// Generates a course on a map `width` × `height` tiles large.
    ///
    /// Maps with a side below 11 tiles have no space for a loop and get a one-way course;
    /// those with a side below 6 tiles stay empty.
    #[must_use]
    pub fn generate(&self, width: usize, height: usize) -> DungeonGrid {
        self.generate_with(width, height, &mut ())
    }

    /// Generates a course and reports its floors in driving order, from the start on, then
    /// the walls, the exit of a one-way course and completion to `visitor`.
    pub fn generate_with<V: DungeonGenerationVisitor>(
        &self,
        width: usize,
        height: usize,
        visitor: &mut V,
    ) -> DungeonGrid {
        let mut dungeon = DungeonGrid::new(width, height);
        let Some(plan) = Plan::new(self.width, width, height) else {
            finish(&mut dungeon, None, visitor);
            return dungeon;
        };

        let mut rng = StdRng::seed_from_u64(self.seed);
        let looped = self.course == Course::Loop && plan.cells.fit_loop();
        let route = if looped {
            route::closed(plan.cells, self.winding, &mut rng)
        } else {
            route::open(plan.cells, self.winding, &mut rng)
        };
        let anchors = plan.anchors(&route, &mut rng);

        for (i, &anchor) in anchors.iter().enumerate() {
            let room = plan.room(route[i], anchor, &mut rng);
            room.carve(&mut dungeon, visitor);

            let next = anchors.get(i + 1).or(anchors.first().filter(|_| looped));
            if let Some(&next) = next {
                carve(&mut dungeon, hull(anchor, next).coords(), visitor);
            }
        }

        let exit = anchors.last().filter(|_| !looped).map(GridRect::center);
        finish(&mut dungeon, exit, visitor);
        dungeon
    }
}

/// How the map is divided into cells, each with space for one room.
#[derive(Debug, Clone, Copy)]
struct Plan {
    /// Width of the course in tiles, after shrinking it to fit the map.
    width: usize,
    /// The cells across and down.
    cells: Cells,
    /// Tiles per cell across and down; the last column and row of each cell stay solid.
    pitch: (usize, usize),
}

impl Plan {
    /// Divides a map of `map_width` × `map_height` tiles, leaving a solid border, or returns
    /// `None` when not even one narrow room fits.
    fn new(width: usize, map_width: usize, map_height: usize) -> Option<Self> {
        let (across, down) = (map_width.checked_sub(1)?, map_height.checked_sub(1)?);
        let widest = (across.min(down) / 2).saturating_sub(3) / 2;
        let width = width.min(widest.max(1));
        let pitch = max_side(width) + 1;
        let cells = Cells {
            columns: across / pitch,
            rows: down / pitch,
        };

        (cells.columns > 0 && cells.rows > 0).then(|| Self {
            width,
            cells,
            pitch: (across / cells.columns, down / cells.rows),
        })
    }

    /// Returns one square of the course's width per cell of `route`. Squares in one column
    /// or row of cells line up, so straight passages of full width join neighbours.
    fn anchors(&self, route: &[usize], rng: &mut StdRng) -> Vec<GridRect> {
        let mut lines = |count: usize, pitch: usize| -> Vec<usize> {
            (0..count)
                .map(|i| 1 + i * pitch + rng.random_range(0..pitch - self.width))
                .collect()
        };
        let columns = lines(self.cells.columns, self.pitch.0);
        let rows = lines(self.cells.rows, self.pitch.1);

        route
            .iter()
            .map(|&cell| {
                let (column, row) = self.cells.position(cell);
                let origin = GridCoord2D::new(columns[column], rows[row]);
                GridRect::new(origin, self.width, self.width)
            })
            .collect()
    }

    /// Draws a room around `anchor`, inside its `cell`.
    fn room(&self, cell: usize, anchor: GridRect, rng: &mut StdRng) -> Room {
        let (column, row) = self.cells.position(cell);
        let (x, width) = self.grow(anchor.left(), column, self.pitch.0, rng);
        let (y, height) = self.grow(anchor.top(), row, self.pitch.1, rng);

        Room {
            rect: GridRect::new(GridCoord2D::new(x, y), width, height),
            anchor,
            cut: rng.random_range(0..=self.width),
        }
    }

    /// Widens the span of the course's width at `start` to at least one and a half times that
    /// width, inside the cell at `index` of `pitch` tiles. Returns the new start and length.
    fn grow(&self, start: usize, index: usize, pitch: usize, rng: &mut StdRng) -> (usize, usize) {
        let longest = max_side(self.width);
        let length = rng.random_range(self.width + self.width.div_ceil(2)..=longest);
        let cell_start = 1 + index * pitch;
        let first = (start + self.width).saturating_sub(length).max(cell_start);
        let last = start.min(cell_start + pitch - 1 - length);

        (rng.random_range(first..=last), length)
    }
}

/// A rectangular room whose corners may be cut.
#[derive(Debug, Clone, Copy)]
struct Room {
    /// The room's bounds.
    rect: GridRect,
    /// The square all passages of the room lead to; its rows and columns are never cut.
    anchor: GridRect,
    /// Tiles cut from each corner along the walls; 0 keeps the corners square.
    cut: usize,
}

impl Room {
    /// Digs the room into `dungeon` and reports its new floors.
    fn carve<V: DungeonGenerationVisitor>(&self, dungeon: &mut DungeonGrid, visitor: &mut V) {
        let tiles = self.rect.coords().filter(|&tile| !self.is_cut(tile));
        carve(dungeon, tiles, visitor);
    }

    /// Returns whether `tile`, inside the bounds, is cut off with a corner.
    fn is_cut(&self, tile: GridCoord2D) -> bool {
        let (rect, anchor) = (self.rect, self.anchor);
        let across = (tile.x - rect.left()).min(rect.right() - tile.x);
        let down = (tile.y - rect.top()).min(rect.bottom() - tile.y);
        let in_passage = (anchor.left()..=anchor.right()).contains(&tile.x)
            || (anchor.top()..=anchor.bottom()).contains(&tile.y);

        !in_passage && across + down < self.cut
    }
}

/// Returns the longest side of a room on a course of `width`.
const fn max_side(width: usize) -> usize {
    2 * width + 2
}

/// Returns the smallest rectangle that covers `a` and `b`.
fn hull(a: GridRect, b: GridRect) -> GridRect {
    let (left, top) = (a.left().min(b.left()), a.top().min(b.top()));
    let (right, bottom) = (a.right().max(b.right()), a.bottom().max(b.bottom()));

    GridRect::new(
        GridCoord2D::new(left, top),
        right - left + 1,
        bottom - top + 1,
    )
}

/// Turns `tiles` into floor and reports those that were not floor before.
fn carve<V: DungeonGenerationVisitor>(
    dungeon: &mut DungeonGrid,
    tiles: impl Iterator<Item = GridCoord2D>,
    visitor: &mut V,
) {
    for coord in tiles {
        if !dungeon.is_floor(coord) {
            dungeon.set(coord, TileType::Floor);
            visitor.on_step(&DungeonGenerationStep::PlaceFloor { coord });
        }
    }
}
