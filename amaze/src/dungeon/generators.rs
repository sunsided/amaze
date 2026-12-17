//! Random-walk dungeon generators and the shared generator interface.
//!
//! [`DungeonGenerator`] is the trait that every dungeon generator in this
//! module implements. [`DungeonWalkGenerator`] ports the random walk of the
//! Unity dungeon tutorial. Generators report their progress as
//! [`DungeonGenerationStep`] values to a [`DungeonGenerationVisitor`].

use crate::dungeon::{DungeonGrid, DungeonType, DynDungeonGrid, TileType};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use crate::grid_rect::GridRect;
use crate::prelude_alloc::*;
use rand::prelude::IndexedRandom;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

/// Generation step for dungeon creation (for animation support).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum DungeonGenerationStep {
    /// A floor tile was placed
    PlaceFloor {
        /// Cell of the new floor tile.
        coord: GridCoord2D,
    },
    /// A room was stamped
    StampRoom {
        /// Center cell of the room.
        center: GridCoord2D,
        /// Tiles from the center to the left and right edge. The room is `2 * half_width + 1` wide.
        half_width: usize,
        /// Tiles from the center to the top and bottom edge. The room is `2 * half_height + 1` high.
        half_height: usize,
    },
    /// A non-overlapping room was placed (Chambers generation)
    PlaceRoom {
        /// Floor area of the room.
        rect: GridRect,
    },
    /// A corridor connecting two rooms was placed (Chambers generation)
    PlaceCorridor {
        /// Floor area of the corridor.
        rect: GridRect,
    },
    /// A wall was placed
    PlaceWall {
        /// Cell of the new wall tile.
        coord: GridCoord2D,
    },
    /// A floor tile was flooded with water (a lake)
    PlaceWater {
        /// Cell of the flooded tile.
        coord: GridCoord2D,
    },
    /// Exit position was set
    SetExit {
        /// Cell of the exit.
        coord: GridCoord2D,
    },
    /// An entity was placed by a furnishing pass
    PlaceEntity {
        /// Cell that holds the entity.
        coord: GridCoord2D,
        /// Kind of the placed entity.
        entity: crate::dungeon::Entity,
    },
    /// Generation complete
    Complete,
}

/// Visitor for dungeon generation steps (for animation).
pub trait DungeonGenerationVisitor {
    /// Receives one generation step, in the order the generator produces them.
    fn on_step(&mut self, step: &DungeonGenerationStep);
}

/// Ignores every step, for generation without animation.
impl DungeonGenerationVisitor for () {
    #[inline]
    fn on_step(&mut self, _step: &DungeonGenerationStep) {}
}

/// Collects every step.
impl DungeonGenerationVisitor for Vec<DungeonGenerationStep> {
    fn on_step(&mut self, step: &DungeonGenerationStep) {
        self.push(step.clone());
    }
}

/// Default visitor that collects steps into a vector.
#[derive(Default)]
pub struct VecDungeonGenerationVisitor {
    /// Received steps, oldest first.
    steps: Vec<DungeonGenerationStep>,
}

impl VecDungeonGenerationVisitor {
    /// Returns the received steps, oldest first.
    #[must_use]
    pub fn into_steps(self) -> Vec<DungeonGenerationStep> {
        self.steps
    }
}

impl DungeonGenerationVisitor for VecDungeonGenerationVisitor {
    fn on_step(&mut self, step: &DungeonGenerationStep) {
        self.steps.push(step.clone());
    }
}

/// No-op visitor for non-instrumented generation.
struct NoOpVisitor;

impl DungeonGenerationVisitor for NoOpVisitor {
    #[inline]
    fn on_step(&mut self, _step: &DungeonGenerationStep) {
        // No-op: don't record steps
    }
}

/// Iterator over dungeon generation steps.
pub struct DungeonGenerationSteps {
    /// Remaining steps, next step first.
    inner: alloc::vec::IntoIter<DungeonGenerationStep>,
}

impl DungeonGenerationSteps {
    /// Creates an iterator that yields `steps` in order.
    #[must_use]
    pub fn new(steps: Vec<DungeonGenerationStep>) -> Self {
        Self {
            inner: steps.into_iter(),
        }
    }
}

impl Iterator for DungeonGenerationSteps {
    type Item = DungeonGenerationStep;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next()
    }
}

/// Trait for dungeon generators.
pub trait DungeonGenerator {
    /// Create a new generator with a random seed.
    #[cfg(feature = "std")]
    #[must_use]
    fn new_random() -> Self
    where
        Self: Sized,
    {
        Self::new_from_seed(rand::random())
    }

    /// Create a new generator with a specific seed.
    fn new_from_seed(seed: u64) -> Self
    where
        Self: Sized;

    /// Generate a dungeon.
    fn generate(&self, width: usize, height: usize, floor_count: usize) -> DungeonGrid;

    /// Generate a dungeon with step-by-step events for animation.
    fn generate_steps(
        &self,
        width: usize,
        height: usize,
        floor_count: usize,
    ) -> DungeonGenerationSteps {
        let _ = self.generate(width, height, floor_count);
        DungeonGenerationSteps::new(vec![DungeonGenerationStep::Complete])
    }

    /// Get the dungeon type this generator produces.
    fn dungeon_type(&self) -> DungeonType;

    /// Get a human-readable name for this generator.
    fn name(&self) -> &'static str {
        self.dungeon_type().name()
    }

    /// Get a description of this generator.
    fn description(&self) -> &'static str {
        self.dungeon_type().description()
    }
}

/// Procedural dungeon generator implementing the Unity random walk algorithms.
///
/// Supports three generation modes:
/// - Caverns: Unconstrained random walk
/// - Rooms: Long corridors with stamped rectangular rooms
/// - Winding: Like Rooms, but with probabilistic room suppression
pub struct DungeonWalkGenerator {
    /// Seed of the random number generator. The same seed gives the same dungeon.
    rng_seed: u64,
    /// Walk mode: caverns, rooms or winding.
    dungeon_type: DungeonType,
    /// Winding hall probability (0-99). Only used for Winding type.
    /// Probability of creating a room is (99 - `winding_hall_probability`) / 100.
    winding_hall_probability: u8,
    /// Minimum long walk distance (inclusive). Only used for Rooms/Winding types.
    /// Unity default: 9
    long_walk_min: usize,
    /// Maximum long walk distance (exclusive upper bound). Only used for Rooms/Winding types.
    /// Unity default: 18 (so range is 9..18, meaning 9-17 inclusive)
    long_walk_max: usize,
    /// Enable dynamic grid resizing during generation
    dynamic_resize: bool,
    /// Initial grid size when dynamic resize is enabled (default 32)
    initial_grid_size: usize,
    /// Padding around final trimmed dungeon (default 0)
    trim_padding: usize,
}

/// Helper struct to reduce parameter count in internal methods
struct WalkContext<'a, V> {
    /// Random source of the whole generation run.
    rng: &'a mut StdRng,
    /// Grid that receives the floor tiles.
    grid: &'a mut DungeonGrid,
    /// Receiver of the generation steps.
    visitor: &'a mut V,
    /// Grid width in tiles. At least 1.
    width: usize,
    /// Grid height in tiles. At least 1.
    height: usize,
    /// Most recent cell that changed to floor. Becomes the exit.
    last_floor: GridCoord2D,
}

/// Helper struct for dynamic grid generation
struct DynWalkContext<'a, V> {
    /// Random source of the whole generation run.
    rng: &'a mut StdRng,
    /// Growing grid that receives the floor tiles.
    dyn_grid: &'a mut DynDungeonGrid,
    /// Receiver of the generation steps.
    visitor: &'a mut V,
    /// World position of the most recent new floor tile. Becomes the exit.
    last_floor_world: (isize, isize),
    /// Side length of the initial grid. Steps report its center as a placeholder cell.
    initial_size: usize,
}

impl DungeonWalkGenerator {
    #[cfg(feature = "std")]
    /// Create a new generator of the specified type with a random seed.
    #[must_use]
    pub fn new_random(dungeon_type: DungeonType) -> Self {
        Self {
            rng_seed: rand::random(),
            dungeon_type,
            winding_hall_probability: 50, // Default Unity value
            long_walk_min: 9,             // Default Unity value
            long_walk_max: 18,            // Default Unity value (exclusive upper bound)
            dynamic_resize: false,
            initial_grid_size: 32,
            trim_padding: 0,
        }
    }

    /// Create a new generator with a specific seed; the same seed, including `0`, gives the
    /// same dungeon.
    #[must_use]
    pub fn new_from_seed(dungeon_type: DungeonType, seed: u64) -> Self {
        Self {
            rng_seed: seed,
            dungeon_type,
            winding_hall_probability: 50,
            long_walk_min: 9,
            long_walk_max: 18,
            dynamic_resize: false,
            initial_grid_size: 32,
            trim_padding: 0,
        }
    }

    /// Set the winding hall probability (0-99). Only affects Winding type.
    #[must_use]
    pub fn with_winding_probability(mut self, probability: u8) -> Self {
        self.winding_hall_probability = probability.min(99);
        self
    }

    /// Set the long walk range (`min`, `max_exclusive`). Only affects Rooms/Winding types.
    /// The walk length will be randomly chosen from `[min, max_exclusive)`.
    ///
    /// # Arguments
    /// * `min` - Minimum walk length (inclusive), clamped to at least 1
    /// * `max_exclusive` - Maximum walk length (exclusive), clamped to at least min+1
    ///
    /// Values are clamped to valid ranges instead of panicking for robustness.
    #[must_use]
    pub fn with_long_walk_range(mut self, min: usize, max_exclusive: usize) -> Self {
        let min = min.max(1); // At least 1 step
        let max_exclusive = max_exclusive.max(min + 1); // At least min+1 to ensure valid range
        self.long_walk_min = min;
        self.long_walk_max = max_exclusive;
        self
    }

    /// Enable or disable dynamic grid resizing during generation.
    /// When enabled, the grid starts small and expands as the walker approaches boundaries.
    /// The final grid is trimmed to the tight bounding box of content.
    #[must_use]
    pub fn with_dynamic_resize(mut self, enabled: bool) -> Self {
        self.dynamic_resize = enabled;
        self
    }

    /// Set the initial grid size when dynamic resize is enabled.
    /// The grid starts as a square of this size and expands as needed.
    #[must_use]
    pub fn with_initial_grid_size(mut self, size: usize) -> Self {
        self.initial_grid_size = size.max(8); // Minimum 8x8
        self
    }

    /// Set the padding around the final trimmed dungeon.
    /// This adds empty tiles around the content bounding box.
    #[must_use]
    pub fn with_trim_padding(mut self, padding: usize) -> Self {
        self.trim_padding = padding;
        self
    }

    /// Generate a dungeon with the configured parameters.
    pub fn generate(&self, width: usize, height: usize, floor_count: usize) -> DungeonGrid {
        self.generate_internal(width, height, floor_count, &mut NoOpVisitor, false)
    }

    /// Generate with animation steps.
    #[must_use]
    pub fn generate_steps(
        &self,
        width: usize,
        height: usize,
        floor_count: usize,
    ) -> DungeonGenerationSteps {
        let mut visitor = VecDungeonGenerationVisitor::default();
        let _ = self.generate_internal(width, height, floor_count, &mut visitor, true);
        DungeonGenerationSteps::new(visitor.into_steps())
    }

    /// Runs the generation in the configured mode after the empty-input check.
    ///
    /// `emit_wall_steps` reports every wall of the output as a step.
    fn generate_internal<V: DungeonGenerationVisitor>(
        &self,
        width: usize,
        height: usize,
        floor_count: usize,
        visitor: &mut V,
        emit_wall_steps: bool,
    ) -> DungeonGrid {
        let mut rng = StdRng::seed_from_u64(self.rng_seed);

        if width == 0 || height == 0 || floor_count == 0 {
            let grid = DungeonGrid::new(width, height);
            visitor.on_step(&DungeonGenerationStep::Complete);
            return grid;
        }

        if self.dynamic_resize {
            self.generate_dynamic(floor_count, visitor, emit_wall_steps, &mut rng)
        } else {
            self.generate_fixed(
                width,
                height,
                floor_count,
                visitor,
                emit_wall_steps,
                &mut rng,
            )
        }
    }

    /// Walks on a grid of fixed size, then trims the grid to its content.
    ///
    /// The walk starts at the grid center. The last new floor tile becomes the exit.
    fn generate_fixed<V: DungeonGenerationVisitor>(
        &self,
        width: usize,
        height: usize,
        floor_count: usize,
        visitor: &mut V,
        emit_wall_steps: bool,
        rng: &mut StdRng,
    ) -> DungeonGrid {
        let mut grid = DungeonGrid::new(width, height);

        // Cap floor_count to max possible tiles (leaving some margin for walls)
        let max_possible_floor = width.saturating_mul(height).saturating_mul(9) / 10; // 90% max
        let target_floor_count = floor_count.min(max_possible_floor);
        let max_stalled_iterations = target_floor_count
            .max(width.saturating_mul(height) / 10)
            .max(1000);

        let start = GridCoord2D::new(width / 2, height / 2);
        grid.set(start, TileType::Floor);
        visitor.on_step(&DungeonGenerationStep::PlaceFloor { coord: start });

        let mut ctx = WalkContext {
            rng,
            grid: &mut grid,
            visitor,
            width,
            height,
            last_floor: start,
        };
        self.walk_fixed(&mut ctx, start, target_floor_count, max_stalled_iterations);
        let last_floor_pos = ctx.last_floor;

        // Set exit before trimming
        grid.set_exit(last_floor_pos);

        // Trim to content bounds (also calls place_walls and compute_edge_masks)
        grid = grid.trim(self.trim_padding);

        if emit_wall_steps {
            emit_walls(&grid, visitor);
        }

        let trimmed_exit = grid.exit().unwrap_or(last_floor_pos);
        visitor.on_step(&DungeonGenerationStep::SetExit {
            coord: trimmed_exit,
        });

        visitor.on_step(&DungeonGenerationStep::Complete);
        grid
    }

    /// Walks on a fixed grid until it holds `target_floor_count` floor tiles.
    ///
    /// The walk also stops after `max_stalled_iterations` iterations in a row
    /// that add no floor tile.
    fn walk_fixed<V: DungeonGenerationVisitor>(
        &self,
        ctx: &mut WalkContext<V>,
        start: GridCoord2D,
        target_floor_count: usize,
        max_stalled_iterations: usize,
    ) {
        let mut walker_pos = start;
        let mut iterations_since_progress = 0;

        while ctx.grid.floor_count() < target_floor_count {
            let floor_count_before = ctx.grid.floor_count();
            iterations_since_progress += 1;

            if iterations_since_progress > max_stalled_iterations {
                break;
            }

            walker_pos = match self.dungeon_type {
                DungeonType::Caverns => Self::caverns_step(ctx, walker_pos),
                // Chambers is produced by RoomCorridorGenerator; if it ever
                // reaches the walk generator, fall back to Rooms-style stamping.
                DungeonType::Rooms | DungeonType::Winding | DungeonType::Chambers => {
                    self.rooms_step(ctx, walker_pos, target_floor_count)
                }
            };

            if ctx.grid.floor_count() > floor_count_before {
                iterations_since_progress = 0;
            }
        }
    }

    /// Takes one Caverns step on a fixed grid and returns the new walker position.
    fn caverns_step<V: DungeonGenerationVisitor>(
        ctx: &mut WalkContext<V>,
        pos: GridCoord2D,
    ) -> GridCoord2D {
        let next = Self::take_step(ctx.rng, pos, ctx.width, ctx.height);
        if !ctx.grid.is_floor(next) {
            ctx.grid.set(next, TileType::Floor);
            ctx.visitor
                .on_step(&DungeonGenerationStep::PlaceFloor { coord: next });
            ctx.last_floor = next;
        }

        next
    }

    /// Takes one long walk on a fixed grid, maybe followed by a room.
    ///
    /// Returns the new walker position: the end of the long walk.
    fn rooms_step<V: DungeonGenerationVisitor>(
        &self,
        ctx: &mut WalkContext<V>,
        pos: GridCoord2D,
        target_floor_count: usize,
    ) -> GridCoord2D {
        let walker_pos = self.take_long_walk(ctx, pos, target_floor_count);

        if self.should_stamp_room(ctx.rng) && ctx.grid.floor_count() < target_floor_count {
            Self::stamp_room(ctx, walker_pos, target_floor_count);
        }

        walker_pos
    }

    /// Decides if a room follows a long walk.
    ///
    /// Only the Winding type rolls, and it draws one number from `rng`. The
    /// other types always return `true` and draw nothing.
    fn should_stamp_room(&self, rng: &mut StdRng) -> bool {
        if self.dungeon_type == DungeonType::Winding {
            let roll = rng.random_range(0..100);
            roll > self.winding_hall_probability
        } else {
            true
        }
    }

    /// Walks on a grid that grows on demand, then trims it to its content.
    ///
    /// The walk starts at world `(0, 0)`. Steps report the center of the
    /// initial grid as a placeholder cell, because world positions can be
    /// negative. The last new floor tile becomes the exit.
    fn generate_dynamic<V: DungeonGenerationVisitor>(
        &self,
        floor_count: usize,
        visitor: &mut V,
        emit_wall_steps: bool,
        rng: &mut StdRng,
    ) -> DungeonGrid {
        let initial_size = self.initial_grid_size;
        let mut dyn_grid = DynDungeonGrid::new(initial_size, initial_size);

        // Cap floor_count based on a reasonable maximum
        let max_possible_floor = initial_size.saturating_mul(initial_size).saturating_mul(9) / 10;
        let target_floor_count = floor_count.min(max_possible_floor.max(10000));
        let placeholder = GridCoord2D::new(initial_size / 2, initial_size / 2);

        dyn_grid.ensure_bounds(0, 0, 0, 0);
        dyn_grid.set_world(0, 0, TileType::Floor);
        dyn_grid.update_floor_bounds(0, 0);
        visitor.on_step(&DungeonGenerationStep::PlaceFloor { coord: placeholder });

        let mut ctx = DynWalkContext {
            rng,
            dyn_grid: &mut dyn_grid,
            visitor,
            last_floor_world: (0, 0),
            initial_size,
        };
        self.walk_dynamic(&mut ctx, target_floor_count);
        let last_floor_world = ctx.last_floor_world;

        dyn_grid.set_exit_world(last_floor_world.0, last_floor_world.1);
        visitor.on_step(&DungeonGenerationStep::SetExit { coord: placeholder });

        // Finalize: trim to content bounds with padding
        let final_grid = dyn_grid.finalize(self.trim_padding);

        if emit_wall_steps {
            emit_walls(&final_grid, visitor);
        }

        visitor.on_step(&DungeonGenerationStep::Complete);
        final_grid
    }

    /// Walks on a growing grid until it holds `target_floor_count` floor tiles.
    ///
    /// The walk starts at world `(0, 0)`. It also stops after
    /// `max(target_floor_count, 5000)` iterations in a row that add no floor tile.
    fn walk_dynamic<V: DungeonGenerationVisitor>(
        &self,
        ctx: &mut DynWalkContext<V>,
        target_floor_count: usize,
    ) {
        let mut walker_world = (0isize, 0isize);
        let mut iterations_since_progress = 0;
        let max_stalled_iterations = target_floor_count.max(5000);

        while ctx.dyn_grid.inner().floor_count() < target_floor_count {
            let floor_count_before = ctx.dyn_grid.inner().floor_count();
            iterations_since_progress += 1;

            if iterations_since_progress > max_stalled_iterations {
                break;
            }

            walker_world = match self.dungeon_type {
                DungeonType::Caverns => Self::caverns_step_world(ctx, walker_world),
                // Chambers is produced by RoomCorridorGenerator; if it ever
                // reaches the walk generator, fall back to Rooms-style stamping.
                DungeonType::Rooms | DungeonType::Winding | DungeonType::Chambers => {
                    self.rooms_step_world(ctx, walker_world, target_floor_count)
                }
            };

            if ctx.dyn_grid.inner().floor_count() > floor_count_before {
                iterations_since_progress = 0;
            }
        }
    }

    /// Takes one Caverns step on a growing grid and returns the new walker position.
    fn caverns_step_world<V: DungeonGenerationVisitor>(
        ctx: &mut DynWalkContext<V>,
        pos: (isize, isize),
    ) -> (isize, isize) {
        let (x, y) = Self::take_step_world(ctx.rng, pos);
        ctx.dyn_grid.ensure_bounds(x, y, x, y);

        if !ctx.dyn_grid.is_floor_world(x, y) {
            ctx.dyn_grid.set_world(x, y, TileType::Floor);
            ctx.dyn_grid.update_floor_bounds(x, y);
            ctx.visitor.on_step(&DungeonGenerationStep::PlaceFloor {
                coord: GridCoord2D::new(ctx.initial_size / 2, ctx.initial_size / 2),
            });
            ctx.last_floor_world = (x, y);
        }

        (x, y)
    }

    /// Takes one long walk on a growing grid, maybe followed by a room.
    ///
    /// Returns the new walker position: the end of the long walk.
    fn rooms_step_world<V: DungeonGenerationVisitor>(
        &self,
        ctx: &mut DynWalkContext<V>,
        pos: (isize, isize),
        target_floor_count: usize,
    ) -> (isize, isize) {
        let walker_world = self.take_long_walk_world(ctx, pos, target_floor_count);

        if self.should_stamp_room(ctx.rng)
            && ctx.dyn_grid.inner().floor_count() < target_floor_count
        {
            Self::stamp_room_world(ctx, walker_world, target_floor_count);
        }

        walker_world
    }

    /// Take a single random step in world coordinates (no clamping).
    fn take_step_world(rng: &mut StdRng, pos: (isize, isize)) -> (isize, isize) {
        let &(dx, dy) = DIRECTIONS.choose(rng).unwrap();
        (pos.0 + dx, pos.1 + dy)
    }

    /// Take a single random step in one of 4 directions, staying in bounds.
    ///
    /// `width` and `height` must be at least 1.
    fn take_step(rng: &mut StdRng, pos: GridCoord2D, width: usize, height: usize) -> GridCoord2D {
        let &(dx, dy) = DIRECTIONS.choose(rng).unwrap();
        let new_x = step_clamped(pos.x, dx, width);
        let new_y = step_clamped(pos.y, dy, height);

        GridCoord2D::new(new_x, new_y)
    }

    /// Take a long walk (Unity: `Random.Range(9, 18)` => 9..=17 steps).
    /// Unity picks one direction and walks straight in that direction.
    /// Stops early if target floor count is reached.
    fn take_long_walk<V: DungeonGenerationVisitor>(
        &self,
        ctx: &mut WalkContext<V>,
        start: GridCoord2D,
        target_floor_count: usize,
    ) -> GridCoord2D {
        let walk_length = ctx.rng.random_range(self.long_walk_min..self.long_walk_max);

        // Pick ONE direction for this entire long walk (Unity behavior)
        let &(dx, dy) = DIRECTIONS.choose(ctx.rng).unwrap();

        let mut pos = start;

        // Walk straight in that direction for walk_length steps
        for _ in 0..walk_length {
            // Stop early if we've reached the target floor count
            if ctx.grid.floor_count() >= target_floor_count {
                break;
            }

            let new_x = step_clamped(pos.x, dx, ctx.width);
            let new_y = step_clamped(pos.y, dy, ctx.height);
            pos = GridCoord2D::new(new_x, new_y);

            if !ctx.grid.is_floor(pos) {
                ctx.grid.set(pos, TileType::Floor);
                ctx.visitor
                    .on_step(&DungeonGenerationStep::PlaceFloor { coord: pos });
                ctx.last_floor = pos;
            }
        }

        pos
    }

    /// Stamp a rectangular room centered at pos.
    /// Unity: half-sizes are `Random.Range(1, 5)` => 1..=4, so room size is (2*hw+1) x (2*hh+1).
    /// Stops stamping if floor count reaches target to respect cap.
    fn stamp_room<V: DungeonGenerationVisitor>(
        ctx: &mut WalkContext<V>,
        center: GridCoord2D,
        target_floor_count: usize,
    ) {
        let half_width = ctx.rng.random_range(1..5); // Unity: Random.Range(1,5) = 1..=4
        let half_height = ctx.rng.random_range(1..5);

        ctx.visitor.on_step(&DungeonGenerationStep::StampRoom {
            center,
            half_width,
            half_height,
        });

        let min_x = center.x.saturating_sub(half_width);
        let max_x = (center.x + half_width).min(ctx.grid.width() - 1);
        let min_y = center.y.saturating_sub(half_height);
        let max_y = (center.y + half_height).min(ctx.grid.height() - 1);

        for y in min_y..=max_y {
            for x in min_x..=max_x {
                // Stop stamping if we've reached the target floor count
                if ctx.grid.floor_count() >= target_floor_count {
                    return;
                }

                let coord = GridCoord2D::new(x, y);
                if !ctx.grid.is_floor(coord) {
                    ctx.grid.set(coord, TileType::Floor);
                    ctx.visitor
                        .on_step(&DungeonGenerationStep::PlaceFloor { coord });
                    ctx.last_floor = coord;
                }
            }
        }
    }

    /// Take a long walk in world coordinates (no clamping, expands grid as needed).
    fn take_long_walk_world<V: DungeonGenerationVisitor>(
        &self,
        ctx: &mut DynWalkContext<V>,
        start: (isize, isize),
        target_floor_count: usize,
    ) -> (isize, isize) {
        let walk_length = ctx.rng.random_range(self.long_walk_min..self.long_walk_max);

        let &(dx, dy) = DIRECTIONS.choose(ctx.rng).unwrap();

        let mut pos = start;

        for _ in 0..walk_length {
            if ctx.dyn_grid.inner().floor_count() >= target_floor_count {
                break;
            }

            pos = (pos.0 + dx, pos.1 + dy);

            // Ensure grid has space
            ctx.dyn_grid.ensure_bounds(pos.0, pos.1, pos.0, pos.1);

            if !ctx.dyn_grid.is_floor_world(pos.0, pos.1) {
                ctx.dyn_grid.set_world(pos.0, pos.1, TileType::Floor);
                ctx.dyn_grid.update_floor_bounds(pos.0, pos.1);
                ctx.visitor.on_step(&DungeonGenerationStep::PlaceFloor {
                    coord: GridCoord2D::new(ctx.initial_size / 2, ctx.initial_size / 2),
                });
                ctx.last_floor_world = pos;
            }
        }

        pos
    }

    /// Stamp a rectangular room in world coordinates.
    fn stamp_room_world<V: DungeonGenerationVisitor>(
        ctx: &mut DynWalkContext<V>,
        center: (isize, isize),
        target_floor_count: usize,
    ) {
        let half_width = ctx.rng.random_range(1..5);
        let half_height = ctx.rng.random_range(1..5);

        ctx.visitor.on_step(&DungeonGenerationStep::StampRoom {
            center: GridCoord2D::new(ctx.initial_size / 2, ctx.initial_size / 2),
            half_width,
            half_height,
        });

        let half_w = isize::try_from(half_width).expect("half width is below 5");
        let half_h = isize::try_from(half_height).expect("half height is below 5");
        let min_x = center.0 - half_w;
        let max_x = center.0 + half_w;
        let min_y = center.1 - half_h;
        let max_y = center.1 + half_h;

        // Ensure bounds for the entire room
        ctx.dyn_grid.ensure_bounds(min_x, min_y, max_x, max_y);

        for y in min_y..=max_y {
            for x in min_x..=max_x {
                if ctx.dyn_grid.inner().floor_count() >= target_floor_count {
                    return;
                }

                if !ctx.dyn_grid.is_floor_world(x, y) {
                    ctx.dyn_grid.set_world(x, y, TileType::Floor);
                    ctx.dyn_grid.update_floor_bounds(x, y);
                    ctx.visitor.on_step(&DungeonGenerationStep::PlaceFloor {
                        coord: GridCoord2D::new(ctx.initial_size / 2, ctx.initial_size / 2),
                    });
                    ctx.last_floor_world = (x, y);
                }
            }
        }
    }
}

/// The four walk directions as `(dx, dy)`: up, right, down, left.
///
/// The order is part of the seeded output: a random index picks from it.
const DIRECTIONS: [(isize, isize); 4] = [
    (0, -1), // up
    (1, 0),  // right
    (0, 1),  // down
    (-1, 0), // left
];

/// Moves `coord` by `delta` and clamps the result into `0..len`.
///
/// `len` must be at least 1.
fn step_clamped(coord: usize, delta: isize, len: usize) -> usize {
    coord.saturating_add_signed(delta).min(len - 1)
}

/// Reports a [`DungeonGenerationStep::PlaceWall`] for every wall of `grid`, row by row.
fn emit_walls<V: DungeonGenerationVisitor>(grid: &DungeonGrid, visitor: &mut V) {
    for y in 0..grid.height() {
        for x in 0..grid.width() {
            let coord = GridCoord2D::new(x, y);
            if grid.get(coord).unwrap().is_wall() {
                visitor.on_step(&DungeonGenerationStep::PlaceWall { coord });
            }
        }
    }
}

impl DungeonGenerator for DungeonWalkGenerator {
    fn new_from_seed(seed: u64) -> Self {
        Self::new_from_seed(DungeonType::Caverns, seed)
    }

    fn generate(&self, width: usize, height: usize, floor_count: usize) -> DungeonGrid {
        DungeonWalkGenerator::generate(self, width, height, floor_count)
    }

    fn generate_steps(
        &self,
        width: usize,
        height: usize,
        floor_count: usize,
    ) -> DungeonGenerationSteps {
        DungeonWalkGenerator::generate_steps(self, width, height, floor_count)
    }

    fn dungeon_type(&self) -> DungeonType {
        self.dungeon_type
    }
}

#[cfg(test)]
mod generator_tests {
    use super::*;

    #[test]
    fn test_generator_dynamic_produces_tight_grid() {
        let generator = DungeonWalkGenerator::new_random(DungeonType::Caverns)
            .with_dynamic_resize(true)
            .with_initial_grid_size(32)
            .with_trim_padding(0);

        // Request more floors than the initial 32x32 grid can hold at center
        let grid = generator.generate(40, 30, 500);

        // The grid should be trimmed to fit the content tightly
        // With 500 floors, the grid should be reasonably sized
        assert!(grid.width() <= 100);
        assert!(grid.height() <= 100);
        assert!(grid.floor_count() > 0);
    }

    #[test]
    fn test_generator_dynamic_with_padding() {
        let generator = DungeonWalkGenerator::new_random(DungeonType::Caverns)
            .with_dynamic_resize(true)
            .with_initial_grid_size(32)
            .with_trim_padding(2);

        let grid = generator.generate(40, 30, 100);

        assert!(grid.width() > 0);
        assert!(grid.height() > 0);
        assert!(grid.floor_count() > 0);
    }

    #[test]
    fn test_generator_fixed_mode_trims_output() {
        let generator = DungeonWalkGenerator::new_from_seed(DungeonType::Caverns, 42)
            .with_dynamic_resize(false)
            .with_trim_padding(0);

        let grid = generator.generate(40, 30, 200);

        // Fixed mode should trim to content bounds (at least one dimension should be smaller)
        assert!(grid.width() <= 40);
        assert!(grid.height() <= 30);
        assert!(grid.floor_count() > 0);
        // Verify trimming actually occurred (at least one dimension reduced)
        assert!(grid.width() < 40 || grid.height() < 30);
    }

    #[test]
    fn test_generator_fixed_mode_with_padding() {
        let generator = DungeonWalkGenerator::new_random(DungeonType::Caverns)
            .with_dynamic_resize(false)
            .with_trim_padding(2);

        let grid = generator.generate(40, 30, 200);

        assert!(grid.width() > 0);
        assert!(grid.height() > 0);
        assert!(grid.floor_count() > 0);
    }

    #[test]
    fn test_generator_dynamic_rooms_type() {
        let generator = DungeonWalkGenerator::new_random(DungeonType::Rooms)
            .with_dynamic_resize(true)
            .with_initial_grid_size(32);

        let grid = generator.generate(40, 30, 300);

        assert!(grid.floor_count() > 0);
        assert!(grid.width() > 0);
        assert!(grid.height() > 0);
    }

    #[test]
    fn test_generator_dynamic_winding_type() {
        let generator = DungeonWalkGenerator::new_random(DungeonType::Winding)
            .with_dynamic_resize(true)
            .with_initial_grid_size(32)
            .with_winding_probability(50);

        let grid = generator.generate(40, 30, 300);

        assert!(grid.floor_count() > 0);
        assert!(grid.width() > 0);
        assert!(grid.height() > 0);
    }
}
