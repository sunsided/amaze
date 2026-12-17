//! Diablo-style cathedral levels: rooms budding off rooms, then fix-up passes.

use crate::prelude_alloc::*;
mod fixups;
#[cfg(test)]
mod tests;

pub use fixups::FixUp;

use super::carving::centre;
use super::{DungeonGenerationStep, DungeonGenerationVisitor, DungeonGrid, TileType};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use crate::grid_rect::GridRect;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

/// A Diablo-style cathedral level (after Boris the Brave's write-up of Diablo 1): a central
/// room, or with a coin flip a spine of three rooms joined by a wide hall, then rooms that
/// bud off every room's sides, each new generation on the other axis, kept where they fit
/// behind a one-tile wall with a door in its middle. Fix-up passes then reshape the result.
///
/// # Examples
///
/// ```
/// use amaze::dungeon::{Cathedral, FixUp};
///
/// let dungeon = Cathedral::new(2).with_fix_ups(&[FixUp::Pillars, FixUp::FillNooks]).generate(80, 60);
/// let exit = dungeon.exit().unwrap();
/// assert_eq!(dungeon.reachable_floors(exit).len(), dungeon.floor_count());
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Cathedral {
    /// Seed of the random number generator.
    seed: u64,
    /// Chance that a room grows a room on one of its sides.
    bud_chance: f64,
    /// The fix-up passes, run in order.
    fix_ups: Vec<FixUp>,
}

impl Cathedral {
    /// Creates a generator with a bud chance of 0.8 and pillars as the only fix-up that
    /// always produces the same level for the same seed.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            bud_chance: 0.8,
            fix_ups: vec![FixUp::Pillars],
        }
    }

    #[cfg(feature = "std")]
    /// Creates a generator with a random seed.
    #[must_use]
    pub fn new_random() -> Self {
        Self::new(rand::random())
    }

    /// Sets the chance that a room grows a room on one of its sides; values outside
    /// `0..=1` are clamped.
    ///
    /// # Panics
    ///
    /// Panics when `bud_chance` is NaN.
    #[must_use]
    pub fn with_bud_chance(mut self, bud_chance: f64) -> Self {
        assert!(!bud_chance.is_nan(), "the bud chance must be a number");
        self.bud_chance = bud_chance.clamp(0.0, 1.0);
        self
    }

    /// Sets the fix-up passes, run in the given order after budding.
    #[must_use]
    pub fn with_fix_ups(mut self, fix_ups: &[FixUp]) -> Self {
        self.fix_ups = fix_ups.to_vec();
        self
    }

    /// Generates a level `width` × `height` tiles large.
    #[must_use]
    pub fn generate(&self, width: usize, height: usize) -> DungeonGrid {
        self.generate_with(width, height, &mut ())
    }

    /// Generates a level and reports rooms, halls and doors as they are carved, each fix-up
    /// change, the walls, the exit and completion to `visitor`.
    pub fn generate_with<V: DungeonGenerationVisitor>(
        &self,
        width: usize,
        height: usize,
        visitor: &mut V,
    ) -> DungeonGrid {
        let mut rng = StdRng::seed_from_u64(self.seed);
        let mut level = Level {
            dungeon: DungeonGrid::new(width, height),
            rooms: Vec::new(),
            visitor,
        };

        let seeds = level.place_core(&mut rng);
        for (room, vertical) in seeds {
            self.bud(&mut level, room, vertical, &mut rng);
        }

        for fix_up in &self.fix_ups {
            fix_up.apply(&mut level.dungeon, &level.rooms, level.visitor);
        }

        level.finish();
        level.dungeon
    }

    /// Tries to grow a room on both sides of `room` along one axis (left and right, or with
    /// `vertical` above and below) and recurses into each new room on the other axis.
    fn bud<V: DungeonGenerationVisitor>(
        &self,
        level: &mut Level<'_, V>,
        room: GridRect,
        vertical: bool,
        rng: &mut StdRng,
    ) {
        for forward in [false, true] {
            if !rng.random_bool(self.bud_chance) {
                continue;
            }

            let size = (rng.random_range(4..=10), rng.random_range(4..=10));
            let Some((child, door)) = beside(room, size, vertical, forward) else {
                continue;
            };
            if level.is_free(child) {
                level.carve_room(child);
                level.carve(GridRect::new(door, 1, 1));
                self.bud(level, child, !vertical, rng);
            }
        }
    }
}

#[cfg(feature = "std")]
impl Default for Cathedral {
    fn default() -> Self {
        Self::new_random()
    }
}

/// A level under construction.
struct Level<'v, V> {
    /// The tiles.
    dungeon: DungeonGrid,
    /// The rooms, in carving order; the first is the central one.
    rooms: Vec<GridRect>,
    /// Receives the steps.
    visitor: &'v mut V,
}

impl<V: DungeonGenerationVisitor> Level<'_, V> {
    /// Carves the central room, or with a coin flip a spine of three rooms along a random
    /// axis joined by a three-tile hall. Returns the rooms to bud from, with the axis to
    /// bud along; nothing when the map is too small.
    fn place_core(&mut self, rng: &mut StdRng) -> Vec<(GridRect, bool)> {
        let (width, height) = (self.dungeon.width(), self.dungeon.height());
        let middle = GridCoord2D::new(width / 2, height / 2);
        let central = around(middle, rng.random_range(6..=10), rng.random_range(6..=10));
        if !central.is_some_and(|room| self.is_free(room)) {
            return Vec::new();
        }

        let central = central.expect("checked above");
        self.carve_room(central);
        if !rng.random_bool(0.5) {
            return vec![(central, false), (central, true)];
        }

        let vertical = rng.random_bool(0.5);
        let mut seeds = vec![(central, !vertical)];
        for forward in [false, true] {
            let size = (rng.random_range(5..=8), rng.random_range(5..=8));
            let Some((wing, _)) = beside_at(central, size, vertical, forward, 4) else {
                continue;
            };
            if self.is_free(wing) {
                self.carve(hall(central, wing, vertical));
                self.carve_room(wing);
                seeds.push((wing, !vertical));
            }
        }

        seeds
    }

    /// Returns whether `rect` and a one-tile ring around it are empty and inside the map,
    /// one tile away from its border.
    fn is_free(&self, rect: GridRect) -> bool {
        let inside = rect.origin.x >= 2
            && rect.origin.y >= 2
            && rect.origin.x + rect.width + 2 <= self.dungeon.width()
            && rect.origin.y + rect.height + 2 <= self.dungeon.height();
        let ring = GridRect::new(
            GridCoord2D::new(
                rect.origin.x.saturating_sub(1),
                rect.origin.y.saturating_sub(1),
            ),
            rect.width + 2,
            rect.height + 2,
        );

        inside
            && ring
                .coords()
                .all(|coord| self.dungeon.get(coord) == Some(TileType::Empty))
    }

    /// Returns every tile of the map, row by row.
    fn tiles(&self) -> impl Iterator<Item = GridCoord2D> + use<V> {
        let width = self.dungeon.width();

        (0..self.dungeon.height())
            .flat_map(move |y| (0..width).map(move |x| GridCoord2D::new(x, y)))
    }

    /// Carves `rect` as a room and records it.
    fn carve_room(&mut self, rect: GridRect) {
        rect.coords()
            .for_each(|coord| self.dungeon.set(coord, TileType::Floor));
        self.rooms.push(rect);
        self.visitor
            .on_step(&DungeonGenerationStep::PlaceRoom { rect });
    }

    /// Carves `rect` as floor and reports each new floor.
    fn carve(&mut self, rect: GridRect) {
        for coord in rect.coords() {
            if self.dungeon.get(coord) != Some(TileType::Floor) {
                self.dungeon.set(coord, TileType::Floor);
                self.visitor
                    .on_step(&DungeonGenerationStep::PlaceFloor { coord });
            }
        }
    }

    /// Places walls, reports the new ones (pillars were reported when raised), sets the
    /// exit to the floor farthest from the central room's first floor (its centre may hold
    /// a pillar) and reports completion.
    fn finish(&mut self) {
        let raised: Vec<bool> = self
            .tiles()
            .map(|c| self.dungeon.get(c) == Some(TileType::Wall))
            .collect();
        self.dungeon.place_walls8();
        for (coord, raised) in self.tiles().zip(raised) {
            if !raised && self.dungeon.get(coord) == Some(TileType::Wall) {
                self.visitor
                    .on_step(&DungeonGenerationStep::PlaceWall { coord });
            }
        }

        let start = self.rooms.first().and_then(|room| {
            room.coords()
                .find(|&c| self.dungeon.get(c) == Some(TileType::Floor))
        });
        let farthest = start.and_then(|start| self.dungeon.reachable_floors(start).last().copied());
        if let Some(exit) = farthest {
            self.dungeon.set_exit(exit);
            self.visitor
                .on_step(&DungeonGenerationStep::SetExit { coord: exit });
        }

        self.visitor.on_step(&DungeonGenerationStep::Complete);
    }
}

/// Returns the `width` × `height` rectangle centred on `middle`, or `None` when it would
/// reach past the top or left edge.
fn around(middle: GridCoord2D, width: usize, height: usize) -> Option<GridRect> {
    let x = middle.x.checked_sub(width / 2)?;
    let y = middle.y.checked_sub(height / 2)?;

    Some(GridRect::new(GridCoord2D::new(x, y), width, height))
}

/// Returns a room of `size` beside `room` behind a one-tile wall, centred on the side, and
/// the door tile in that wall.
fn beside(
    room: GridRect,
    size: (usize, usize),
    vertical: bool,
    forward: bool,
) -> Option<(GridRect, GridCoord2D)> {
    beside_at(room, size, vertical, forward, 1)
}

/// Returns a room of `size` beside `room`, `gap` tiles away and centred on the side, and
/// the tile in the middle of the gap next to `room`.
fn beside_at(
    room: GridRect,
    (width, height): (usize, usize),
    vertical: bool,
    forward: bool,
    gap: usize,
) -> Option<(GridRect, GridCoord2D)> {
    let mid = centre(room);
    let (x, y, door) = match (vertical, forward) {
        (false, true) => (
            room.origin.x + room.width + gap,
            mid.y.checked_sub(height / 2)?,
            GridCoord2D::new(room.origin.x + room.width, mid.y),
        ),
        (false, false) => (
            room.origin.x.checked_sub(gap + width)?,
            mid.y.checked_sub(height / 2)?,
            GridCoord2D::new(room.origin.x.checked_sub(1)?, mid.y),
        ),
        (true, true) => (
            mid.x.checked_sub(width / 2)?,
            room.origin.y + room.height + gap,
            GridCoord2D::new(mid.x, room.origin.y + room.height),
        ),
        (true, false) => (
            mid.x.checked_sub(width / 2)?,
            room.origin.y.checked_sub(gap + height)?,
            GridCoord2D::new(mid.x, room.origin.y.checked_sub(1)?),
        ),
    };

    Some((GridRect::new(GridCoord2D::new(x, y), width, height), door))
}

/// Returns the three-tile-wide hall between the central room and a spine wing along the
/// spine's axis.
fn hall(central: GridRect, wing: GridRect, vertical: bool) -> GridRect {
    let mid = centre(central);
    if vertical {
        let (top, bottom) = if wing.origin.y > central.origin.y {
            (central.origin.y + central.height, wing.origin.y)
        } else {
            (wing.origin.y + wing.height, central.origin.y)
        };
        GridRect::new(GridCoord2D::new(mid.x - 1, top), 3, bottom - top)
    } else {
        let (left, right) = if wing.origin.x > central.origin.x {
            (central.origin.x + central.width, wing.origin.x)
        } else {
            (wing.origin.x + wing.width, central.origin.x)
        };
        GridRect::new(GridCoord2D::new(left, mid.y - 1), right - left, 3)
    }
}
