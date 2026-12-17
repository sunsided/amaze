//! Fix-up passes that reshape a cathedral level after budding.

use crate::dungeon::{DungeonGenerationStep, DungeonGenerationVisitor, DungeonGrid, TileType};
use crate::grid_coord_2d::{GetCoordinateBounds2D, GridCoord2D};
use crate::grid_rect::GridRect;
use crate::prelude_alloc::*;

/// A fix-up pass; each keeps every floor reachable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixUp {
    /// Raises single-tile pillars on a three-tile grid inside rooms at least 7 tiles on
    /// each side, two tiles in from their walls.
    Pillars,
    /// Turns every empty tile with three or four floor neighbours into floor, repeatedly,
    /// which smooths notches in walls.
    FillNooks,
}

impl FixUp {
    /// Runs the pass over `dungeon` with its `rooms`, reporting each changed tile.
    pub(super) fn apply<V: DungeonGenerationVisitor>(
        self,
        dungeon: &mut DungeonGrid,
        rooms: &[GridRect],
        visitor: &mut V,
    ) {
        match self {
            Self::Pillars => rooms
                .iter()
                .for_each(|&room| raise_pillars(dungeon, room, visitor)),
            Self::FillNooks => fill_nooks(dungeon, visitor),
        }
    }
}

/// Raises pillars in `room` if it is large enough. Pillars are single tiles three apart,
/// so floor surrounds each of them and the room stays connected.
fn raise_pillars<V: DungeonGenerationVisitor>(
    dungeon: &mut DungeonGrid,
    room: GridRect,
    visitor: &mut V,
) {
    if room.width < 7 || room.height < 7 {
        return;
    }

    let (right, bottom) = (
        room.origin.x + room.width - 2,
        room.origin.y + room.height - 2,
    );
    for y in (room.origin.y + 2..bottom).step_by(3) {
        for x in (room.origin.x + 2..right).step_by(3) {
            let coord = GridCoord2D::new(x, y);
            dungeon.set(coord, TileType::Wall);
            visitor.on_step(&DungeonGenerationStep::PlaceWall { coord });
        }
    }
}

/// Fills empty tiles with three or more floor neighbours until none is left.
fn fill_nooks<V: DungeonGenerationVisitor>(dungeon: &mut DungeonGrid, visitor: &mut V) {
    loop {
        let nooks: Vec<GridCoord2D> = (1..dungeon.height().saturating_sub(1))
            .flat_map(|y| {
                (1..dungeon.width().saturating_sub(1)).map(move |x| GridCoord2D::new(x, y))
            })
            .filter(|&coord| dungeon.get(coord) == Some(TileType::Empty))
            .filter(|&coord| {
                dungeon
                    .neighbour_mask4(coord, |t| t == Some(TileType::Floor))
                    .count_ones()
                    >= 3
            })
            .collect();
        if nooks.is_empty() {
            return;
        }

        for coord in nooks {
            dungeon.set(coord, TileType::Floor);
            visitor.on_step(&DungeonGenerationStep::PlaceFloor { coord });
        }
    }
}
