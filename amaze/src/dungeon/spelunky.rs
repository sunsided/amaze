//! Template-path levels: a guaranteed path through a grid of template rooms (Spelunky style).

use crate::prelude_alloc::*;
mod templates;
#[cfg(test)]
mod tests;

use super::{DungeonGenerationStep, DungeonGenerationVisitor, DungeonGrid, TileType};
use crate::collections::HashSet;
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use crate::grid_rect::GridRect;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use templates::{EAST, HEIGHT, NORTH, SOUTH, TEMPLATES, WEST, WIDTH};

/// A template-path level (after Derek Yu's Spelunky, as explained by Darius Kazemi): a grid
/// of rooms, a solution path that wanders sideways through each row and drops to the next
/// until it leaves the bottom row, and for every room an ASCII template whose exits cover
/// the sides the path needs. Rooms off the path open random sides. Random chunks turn solid
/// where the room stays connected, and floors the entrance cannot reach are removed.
///
/// The path starts in the top row and ends in the bottom row, where the exit is set.
///
/// # Examples
///
/// ```
/// use amaze::dungeon::TemplateLevel;
///
/// let dungeon = TemplateLevel::new(8).generate();
/// let exit = dungeon.exit().unwrap();
/// assert_eq!(dungeon.reachable_floors(exit).len(), dungeon.floor_count());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TemplateLevel {
    /// Seed of the random number generator.
    seed: u64,
    /// Rooms per row, at least 1.
    cols: usize,
    /// Rows of rooms, at least 1.
    rows: usize,
}

impl TemplateLevel {
    /// Creates a generator for a 4 × 4 room level that always produces the same level for
    /// the same seed.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            cols: 4,
            rows: 4,
        }
    }

    #[cfg(feature = "std")]
    /// Creates a generator with a random seed.
    #[must_use]
    pub fn new_random() -> Self {
        Self::new(rand::random())
    }

    /// Sets the number of rooms per row and of rows; rooms are 10 × 8 tiles.
    ///
    /// # Panics
    ///
    /// Panics when `cols` or `rows` is zero.
    #[must_use]
    pub const fn with_rooms(mut self, cols: usize, rows: usize) -> Self {
        assert!(cols > 0 && rows > 0, "a level needs at least one room");
        self.cols = cols;
        self.rows = rows;
        self
    }

    /// Generates the level.
    #[must_use]
    pub fn generate(&self) -> DungeonGrid {
        self.generate_with(&mut ())
    }

    /// Generates the level and reports each room with its floors (path rooms first), the
    /// walls, the exit and completion to `visitor`.
    ///
    /// # Panics
    ///
    /// Does not panic in practice: the solution path always holds at least its
    /// first room, so taking its last room cannot fail.
    pub fn generate_with<V: DungeonGenerationVisitor>(&self, visitor: &mut V) -> DungeonGrid {
        let mut rng = StdRng::seed_from_u64(self.seed);
        let (path, mut exits) = self.walk(&mut rng);
        let mut on_path = vec![false; self.cols * self.rows];
        for &cell in &path {
            on_path[cell] = true;
        }

        let mut order = path.clone();
        order.extend((0..self.cols * self.rows).filter(|&cell| !on_path[cell]));

        let mut dungeon = DungeonGrid::new(self.cols * WIDTH, self.rows * HEIGHT);
        for &cell in &order[path.len()..] {
            exits[cell] = self.random_sides(cell, &mut rng);
        }

        for &cell in &order {
            self.stamp(&mut dungeon, cell, exits[cell], &mut rng);
        }

        let entrance = self.first_floor(&dungeon, path[0]);
        let reach: HashSet<GridCoord2D> = dungeon.reachable_floors(entrance).into_iter().collect();
        let exit = self.exit(
            &dungeon,
            *path.last().expect("the path is never empty"),
            &reach,
        );
        self.report(&mut dungeon, &order, &reach, visitor);
        finish(&mut dungeon, exit, visitor);

        dungeon
    }

    /// Walks the solution path: from a random room in the top row, run left or right, and
    /// drop a row with chance 1/5 or at the edge, until dropping out of the bottom row.
    /// Returns the path's rooms in order and, per room, the sides it must open.
    fn walk(&self, rng: &mut StdRng) -> (Vec<usize>, Vec<u8>) {
        let mut exits = vec![0; self.cols * self.rows];
        let (mut x, mut y) = (rng.random_range(0..self.cols), 0);
        let mut path = vec![x];
        let mut right = rng.random_bool(0.5);
        loop {
            let blocked = if right { x + 1 == self.cols } else { x == 0 };
            let cell = y * self.cols + x;
            if blocked || rng.random_range(0..5) == 0 {
                if y + 1 == self.rows {
                    return (path, exits);
                }

                y += 1;
                right = rng.random_bool(0.5);
                exits[cell] |= SOUTH;
                exits[cell + self.cols] |= NORTH;
            } else {
                x = if right { x + 1 } else { x - 1 };
                exits[cell] |= if right { EAST } else { WEST };
                exits[y * self.cols + x] |= if right { WEST } else { EAST };
            }

            path.push(y * self.cols + x);
        }
    }

    /// Returns random sides of the off-path room `cell`, only towards rooms of the level.
    fn random_sides(&self, cell: usize, rng: &mut StdRng) -> u8 {
        let (x, y) = (cell % self.cols, cell / self.cols);
        let inside = [
            (NORTH, y > 0),
            (EAST, x + 1 < self.cols),
            (SOUTH, y + 1 < self.rows),
            (WEST, x > 0),
        ];

        inside
            .into_iter()
            .filter(|&(_, inside)| inside && rng.random_bool(0.5))
            .fold(0, |sides, (side, _)| sides | side)
    }

    /// Picks a random template that can open every side in `open` and carves it into room
    /// `cell`.
    fn stamp(&self, dungeon: &mut DungeonGrid, cell: usize, open: u8, rng: &mut StdRng) {
        let fitting: Vec<&str> = TEMPLATES
            .iter()
            .copied()
            .filter(|&template| templates::sides(template) & open == open)
            .collect();
        let template = fitting[rng.random_range(0..fitting.len())];
        let floor = templates::instantiate(template, open, rng);
        let origin = self.origin(cell);
        for (tile, _) in floor.iter().enumerate().filter(|&(_, &f)| f) {
            let coord = GridCoord2D::new(origin.x + tile % WIDTH, origin.y + tile / WIDTH);
            dungeon.set(coord, TileType::Floor);
        }
    }

    /// Returns the top-left tile of room `cell`.
    fn origin(&self, cell: usize) -> GridCoord2D {
        GridCoord2D::new((cell % self.cols) * WIDTH, (cell / self.cols) * HEIGHT)
    }

    /// Returns room `cell`'s rectangle.
    fn rect(&self, cell: usize) -> GridRect {
        GridRect::new(self.origin(cell), WIDTH, HEIGHT)
    }

    /// Returns the first floor of room `cell`, row by row.
    fn first_floor(&self, dungeon: &DungeonGrid, cell: usize) -> GridCoord2D {
        self.rect(cell)
            .coords()
            .find(|&coord| dungeon.get(coord) == Some(TileType::Floor))
            .expect("templates always keep floor")
    }

    /// Returns the reachable floor of room `cell` lowest in the level.
    fn exit(
        &self,
        dungeon: &DungeonGrid,
        cell: usize,
        reach: &HashSet<GridCoord2D>,
    ) -> GridCoord2D {
        self.rect(cell)
            .coords()
            .filter(|coord| reach.contains(coord) && dungeon.get(*coord) == Some(TileType::Floor))
            .last()
            .expect("the path reaches its last room")
    }

    /// Removes the floors outside `reach`, and reports each room in `order` with its
    /// remaining floors.
    fn report<V: DungeonGenerationVisitor>(
        &self,
        dungeon: &mut DungeonGrid,
        order: &[usize],
        reach: &HashSet<GridCoord2D>,
        visitor: &mut V,
    ) {
        for &cell in order {
            let rect = self.rect(cell);
            visitor.on_step(&DungeonGenerationStep::PlaceRoom { rect });
            for coord in rect.coords() {
                if dungeon.get(coord) != Some(TileType::Floor) {
                    continue;
                }

                if reach.contains(&coord) {
                    visitor.on_step(&DungeonGenerationStep::PlaceFloor { coord });
                } else {
                    dungeon.set(coord, TileType::Empty);
                }
            }
        }
    }
}

#[cfg(feature = "std")]
impl Default for TemplateLevel {
    fn default() -> Self {
        Self::new_random()
    }
}

/// Places walls, reports them, sets the exit and reports completion.
fn finish<V: DungeonGenerationVisitor>(
    dungeon: &mut DungeonGrid,
    exit: GridCoord2D,
    visitor: &mut V,
) {
    dungeon.place_walls8();
    for y in 0..dungeon.height() {
        for x in 0..dungeon.width() {
            let coord = GridCoord2D::new(x, y);
            if dungeon.get(coord) == Some(TileType::Wall) {
                visitor.on_step(&DungeonGenerationStep::PlaceWall { coord });
            }
        }
    }

    dungeon.set_exit(exit);
    visitor.on_step(&DungeonGenerationStep::SetExit { coord: exit });
    visitor.on_step(&DungeonGenerationStep::Complete);
}
