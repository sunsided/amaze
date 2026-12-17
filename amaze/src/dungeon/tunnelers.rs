//! Tunneler agents that dig corridors, branch and attach rooms (Cogmind style).

use crate::prelude_alloc::*;
#[cfg(test)]
mod tests;

use super::{DungeonGenerationStep, DungeonGenerationVisitor, DungeonGrid, TileType};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use crate::grid_rect::GridRect;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

/// One digging agent.
#[derive(Debug, Clone, Copy)]
struct Tunneler {
    /// Current tile, the centre of the corridor.
    x: i64,
    /// Current row.
    y: i64,
    /// Direction of travel, one of the four unit steps.
    direction: (i64, i64),
    /// Corridor width in tiles, odd.
    width: i64,
    /// Steps left before the tunneler stops.
    life: usize,
}

/// Tunneler dungeons (after Josh Ge's Cogmind map generator): agents dig straight corridors
/// of a set width, turn now and then, spawn child tunnelers sideways and attach rooms to
/// the corridor's side. Digging stops when every tunneler has run out of steps or a share
/// of the map is floor. Everything an agent digs touches what it dug before, so the map is
/// connected.
///
/// # Examples
///
/// ```
/// use amaze::dungeon::Tunnelers;
///
/// let dungeon = Tunnelers::new(5).generate(80, 50);
/// let exit = dungeon.exit().unwrap();
/// assert_eq!(dungeon.reachable_floors(exit).len(), dungeon.floor_count());
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tunnelers {
    /// Seed of the random number generator.
    seed: u64,
    /// Steps the first tunneler may take; children get half of what their parent has left.
    lifetime: usize,
    /// Chance per step to turn left or right.
    turn_chance: f64,
    /// Chance per step to spawn a child tunneler sideways.
    branch_chance: f64,
    /// Chance per step to attach a room to the corridor's side.
    room_chance: f64,
    /// Share of the map that may become floor before digging stops, `0..=1`.
    floor_share: f64,
}

impl Tunnelers {
    /// Creates a generator with Cogmind-like defaults that always produces the same dungeon
    /// for the same seed.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            lifetime: 240,
            turn_chance: 0.06,
            branch_chance: 0.05,
            room_chance: 0.07,
            floor_share: 0.4,
        }
    }

    #[cfg(feature = "std")]
    /// Creates a generator with a random seed.
    #[must_use]
    pub fn new_random() -> Self {
        Self::new(rand::random())
    }

    /// Sets the chances per step to turn, branch and attach a room.
    ///
    /// # Panics
    ///
    /// Panics when a chance is NaN.
    #[must_use]
    pub const fn with_chances(mut self, turn: f64, branch: f64, room: f64) -> Self {
        assert!(
            !turn.is_nan() && !branch.is_nan() && !room.is_nan(),
            "chances must be numbers"
        );
        self.turn_chance = turn.clamp(0.0, 1.0);
        self.branch_chance = branch.clamp(0.0, 1.0);
        self.room_chance = room.clamp(0.0, 1.0);
        self
    }

    /// Sets the first tunneler's lifetime in steps.
    #[must_use]
    pub const fn with_lifetime(mut self, lifetime: usize) -> Self {
        self.lifetime = lifetime;
        self
    }

    /// Sets the share of the map that may become floor.
    ///
    /// # Panics
    ///
    /// Panics when `floor_share` is NaN.
    #[must_use]
    pub const fn with_floor_share(mut self, floor_share: f64) -> Self {
        assert!(!floor_share.is_nan(), "the floor share must be a number");
        self.floor_share = floor_share.clamp(0.0, 1.0);
        self
    }

    /// Generates a dungeon `width` × `height` tiles large.
    #[must_use]
    pub fn generate(&self, width: usize, height: usize) -> DungeonGrid {
        self.generate_with(width, height, &mut ())
    }

    /// Generates a dungeon and reports every dug tile, each room, the walls, the exit and
    /// completion to `visitor`.
    pub fn generate_with<V: DungeonGenerationVisitor>(
        &self,
        width: usize,
        height: usize,
        visitor: &mut V,
    ) -> DungeonGrid {
        let mut rng = StdRng::seed_from_u64(self.seed);
        let mut dungeon = DungeonGrid::new(width, height);
        if width < 7 || height < 7 {
            visitor.on_step(&DungeonGenerationStep::Complete);
            return dungeon;
        }

        let start = GridCoord2D::new(width / 2, height / 2);
        let mut agents = vec![Tunneler {
            x: signed(start.x),
            y: signed(start.y),
            direction: DIRECTIONS[rng.random_range(0..4)],
            width: 3,
            life: self.lifetime,
        }];
        let target = self.floor_share * as_f64(width * height);

        while !agents.is_empty() && as_f64(dungeon.floor_count()) < target {
            let mut children = Vec::new();
            for agent in &mut agents {
                if as_f64(dungeon.floor_count()) >= target {
                    break;
                }

                self.advance(agent, &mut dungeon, &mut rng, &mut children, visitor);
            }

            agents.retain(|agent| agent.life > 0);
            agents.extend(children);
        }

        finish(&mut dungeon, start, visitor);
        dungeon
    }

    /// Digs one step of `agent`: carve, maybe turn, branch or attach a room, then move on.
    fn advance<V: DungeonGenerationVisitor>(
        &self,
        agent: &mut Tunneler,
        dungeon: &mut DungeonGrid,
        rng: &mut StdRng,
        children: &mut Vec<Tunneler>,
        visitor: &mut V,
    ) {
        dig(dungeon, agent, visitor);
        if rng.random_bool(self.room_chance) {
            attach_room(dungeon, agent, rng, visitor);
        }

        if rng.random_bool(self.branch_chance) && agent.life > 8 {
            let width = if rng.random_bool(0.5) { 1 } else { agent.width };
            children.push(Tunneler {
                direction: sideways(agent.direction, rng.random_bool(0.5)),
                width,
                life: agent.life / 2,
                ..*agent
            });
        }

        if rng.random_bool(self.turn_chance) {
            agent.direction = sideways(agent.direction, rng.random_bool(0.5));
        }

        // Turn away from the border instead of digging into it.
        for _ in 0..4 {
            if inside(
                dungeon,
                agent.x + agent.direction.0,
                agent.y + agent.direction.1,
                agent.width,
            ) {
                break;
            }
            agent.direction = sideways(agent.direction, rng.random_bool(0.5));
        }

        let (x, y) = (agent.x + agent.direction.0, agent.y + agent.direction.1);
        if inside(dungeon, x, y, agent.width) {
            (agent.x, agent.y) = (x, y);
        }
        agent.life = agent.life.saturating_sub(1);
    }
}

#[cfg(feature = "std")]
impl Default for Tunnelers {
    fn default() -> Self {
        Self::new_random()
    }
}

/// The four edge directions, y growing downwards.
const DIRECTIONS: [(i64, i64); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// Returns `direction` turned a quarter left or right.
const fn sideways((dx, dy): (i64, i64), left: bool) -> (i64, i64) {
    if left { (dy, -dx) } else { (-dy, dx) }
}

/// Returns whether a corridor of `width` centred on `(x, y)` keeps a wall to the border.
fn inside(dungeon: &DungeonGrid, x: i64, y: i64, width: i64) -> bool {
    let margin = width / 2 + 1;

    x >= margin
        && y >= margin
        && x < signed(dungeon.width()) - margin
        && y < signed(dungeon.height()) - margin
}

/// Carves the corridor cross-section of `agent` at its position.
fn dig<V: DungeonGenerationVisitor>(dungeon: &mut DungeonGrid, agent: &Tunneler, visitor: &mut V) {
    let across = sideways(agent.direction, true);
    let half = agent.width / 2;
    for offset in -half..=half {
        carve(
            dungeon,
            agent.x + across.0 * offset,
            agent.y + across.1 * offset,
            visitor,
        );
    }
}

/// Makes the tile `(x, y)` floor and reports it, if it lies inside and was not floor yet.
fn carve<V: DungeonGenerationVisitor>(dungeon: &mut DungeonGrid, x: i64, y: i64, visitor: &mut V) {
    let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else {
        return;
    };
    let coord = GridCoord2D::new(x, y);
    if dungeon
        .get(coord)
        .is_some_and(|tile| tile != TileType::Floor)
    {
        dungeon.set(coord, TileType::Floor);
        visitor.on_step(&DungeonGenerationStep::PlaceFloor { coord });
    }
}

/// Attaches a random room to one side of the corridor, overlapping its edge so the two
/// connect, if it fits with a wall to the border.
fn attach_room<V: DungeonGenerationVisitor>(
    dungeon: &mut DungeonGrid,
    agent: &Tunneler,
    rng: &mut StdRng,
    visitor: &mut V,
) {
    let (width, height) = (rng.random_range(3..=8), rng.random_range(3..=6));
    let side = sideways(agent.direction, rng.random_bool(0.5));
    let reach = agent.width / 2;
    let edge = (agent.x + side.0 * reach, agent.y + side.1 * reach);

    // The room starts on the corridor's edge tile and extends away from it.
    let x0 = match side.0 {
        1 => edge.0,
        -1 => edge.0 - width + 1,
        _ => edge.0 - width / 2,
    };
    let y0 = match side.1 {
        1 => edge.1,
        -1 => edge.1 - height + 1,
        _ => edge.1 - height / 2,
    };
    let fits = x0 >= 1
        && y0 >= 1
        && x0 + width < signed(dungeon.width())
        && y0 + height < signed(dungeon.height());
    if !fits {
        return;
    }

    let rect = GridRect::new(
        GridCoord2D::new(unsigned(x0), unsigned(y0)),
        unsigned(width),
        unsigned(height),
    );
    visitor.on_step(&DungeonGenerationStep::PlaceRoom { rect });
    for y in y0..y0 + height {
        for x in x0..x0 + width {
            carve(dungeon, x, y, visitor);
        }
    }
}

/// Converts a tile coordinate to `i64`.
fn signed(value: usize) -> i64 {
    i64::try_from(value).expect("tile coordinates fit in i64")
}

/// Converts a coordinate known to be non-negative back to `usize`.
fn unsigned(value: i64) -> usize {
    usize::try_from(value).expect("checked to be inside the map")
}

/// Converts a tile count to `f64`.
fn as_f64(count: usize) -> f64 {
    #[expect(clippy::cast_precision_loss, reason = "tile counts are far below 2^52")]
    let value = count as f64;

    value
}

/// Places walls, reports them, sets the exit to the floor farthest from `start` and reports
/// completion.
fn finish<V: DungeonGenerationVisitor>(
    dungeon: &mut DungeonGrid,
    start: GridCoord2D,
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

    if let Some(exit) = dungeon.reachable_floors(start).last().copied() {
        dungeon.set_exit(exit);
        visitor.on_step(&DungeonGenerationStep::SetExit { coord: exit });
    }

    visitor.on_step(&DungeonGenerationStep::Complete);
}
