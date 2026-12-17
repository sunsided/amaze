//! A cell of a square maze stored as a room with up to four doors to its neighbors.

use crate::direction4::Direction4;
use crate::room4_list::{EnsureIndexConsistency, Room4List, RoomIndex};

/// Encodes the walls in a four-sided room.
pub type Wall4 = Direction4;

/// Encodes the doors in a four-sided room.
pub type Door4 = Direction4;

/// A four-sided room.
#[derive(Debug)]
pub struct Room4<Tag = ()> {
    /// The index of this room in its [`Room4List`].
    index: RoomIndex,
    /// The room behind the north door, or `None` for a wall.
    north: Option<RoomIndex>,
    /// The room behind the south door, or `None` for a wall.
    south: Option<RoomIndex>,
    /// The room behind the east door, or `None` for a wall.
    east: Option<RoomIndex>,
    /// The room behind the west door, or `None` for a wall.
    west: Option<RoomIndex>,
    /// User data attached to this room.
    pub tag: Tag,
}

impl<Tag> Room4<Tag> {
    /// Creates a room at `index` with walls on all four sides.
    pub(crate) fn new_empty(index: RoomIndex, tag: Tag) -> Self {
        Self {
            tag,
            index,
            north: None,
            south: None,
            east: None,
            west: None,
        }
    }

    /// Links this room to `room` through the door in `direction`. `None` puts a wall there.
    ///
    /// Only changes this room: the neighbour does not get a link back.
    ///
    /// # Panics
    ///
    /// Panics if `direction` is not exactly one of [`Direction4::NORTH`],
    /// [`Direction4::SOUTH`], [`Direction4::EAST`] or [`Direction4::WEST`].
    pub fn set_room(&mut self, direction: Direction4, room: Option<RoomIndex>) {
        match direction {
            Direction4::NORTH => self.set_north(room),
            Direction4::SOUTH => self.set_south(room),
            Direction4::EAST => self.set_east(room),
            Direction4::WEST => self.set_west(room),
            _ => panic!("Must specify a trivial direction, got {direction:?}"),
        }
    }

    /// Links this room to `room` through the north door. `None` puts a wall there.
    pub fn set_north<R: Into<Option<RoomIndex>>>(&mut self, room: R) {
        self.north = room.into();
    }

    /// Links this room to `room` through the south door. `None` puts a wall there.
    pub fn set_south<R: Into<Option<RoomIndex>>>(&mut self, room: R) {
        self.south = room.into();
    }

    /// Links this room to `room` through the east door. `None` puts a wall there.
    pub fn set_east<R: Into<Option<RoomIndex>>>(&mut self, room: R) {
        self.east = room.into();
    }

    /// Links this room to `room` through the west door. `None` puts a wall there.
    pub fn set_west<R: Into<Option<RoomIndex>>>(&mut self, room: R) {
        self.west = room.into();
    }

    /// Returns the room behind the north door, or `None` for a wall.
    pub fn north(&self) -> Option<RoomIndex> {
        self.north
    }

    /// Returns the room behind the east door, or `None` for a wall.
    pub fn east(&self) -> Option<RoomIndex> {
        self.east
    }

    /// Returns the room behind the south door, or `None` for a wall.
    pub fn south(&self) -> Option<RoomIndex> {
        self.south
    }

    /// Returns the room behind the west door, or `None` for a wall.
    pub fn west(&self) -> Option<RoomIndex> {
        self.west
    }

    /// Returns `true` if this room has a door in `direction`.
    ///
    /// # Panics
    ///
    /// Panics under the same conditions as [`Room4::get_neighbor`].
    pub fn has_neighbor(&self, direction: Direction4) -> bool {
        self.get_neighbor(direction).is_some()
    }

    /// Returns `true` if this room has at least one door.
    pub fn has_neighbors(&self) -> bool {
        self.north.is_some() || self.south.is_some() || self.east.is_some() || self.west.is_some()
    }

    /// Returns the room behind the door in `direction`, or `None` for a wall.
    ///
    /// # Panics
    ///
    /// Panics if `direction` is not exactly one of [`Direction4::NORTH`],
    /// [`Direction4::SOUTH`], [`Direction4::EAST`] or [`Direction4::WEST`].
    pub fn get_neighbor(&self, direction: Direction4) -> Option<RoomIndex> {
        match direction {
            Direction4::NORTH => self.north,
            Direction4::SOUTH => self.south,
            Direction4::EAST => self.east,
            Direction4::WEST => self.west,
            _ => panic!("Must specify a trivial direction, got {direction:?}"),
        }
    }

    /// Returns the sides of this room that have a door.
    pub fn doors(&self) -> Door4 {
        let mut doors = Door4::NONE;
        if self.north.is_some() {
            doors += Door4::NORTH;
        }
        if self.south.is_some() {
            doors += Door4::SOUTH;
        }
        if self.east.is_some() {
            doors += Door4::EAST;
        }
        if self.west.is_some() {
            doors += Door4::WEST;
        }
        doors
    }

    /// Returns the sides of this room that have a wall. This is the complement of
    /// [`Room4::doors`].
    #[inline]
    pub fn walls(&self) -> Wall4 {
        !self.doors()
    }

    /// Returns the index of this room in its [`Room4List`].
    #[inline]
    pub fn index(&self) -> RoomIndex {
        self.index
    }
}

/// Sets `existing_value`, the `name` link of room `other_index`, to `self_index`.
///
/// In debug builds, asserts that the link is empty or already points to `self_index`. The
/// `name` is the side of the other room and only appears in the assertion message.
fn ensure_index_matches_and_apply(
    name: &str,
    self_index: RoomIndex,
    other_index: RoomIndex,
    existing_value: &mut Option<RoomIndex>,
) {
    debug_assert!(
        existing_value.is_none() || existing_value.unwrap() == self_index,
        "Attempted to set '{name}' index of {other_index} to {self_index}, but it was already set to a {conflicting_value}",
        name = name,
        other_index = other_index,
        self_index = self_index,
        conflicting_value = existing_value.unwrap()
    );

    *existing_value = self_index.into();
}

impl<Tag> EnsureIndexConsistency<Tag> for Room4<Tag> {
    fn propagate_index_to_neighbors(&self, list: &mut Room4List<Tag>) {
        if let Some(north) = self.north {
            let other = &mut list[north];
            ensure_index_matches_and_apply("south", self.index, other.index, &mut other.south);
        }
        if let Some(south) = self.south {
            let other = &mut list[south];
            ensure_index_matches_and_apply("north", self.index, other.index, &mut other.north);
        }
        if let Some(east) = self.east {
            let other = &mut list[east];
            ensure_index_matches_and_apply("west", self.index, other.index, &mut other.west);
        }
        if let Some(west) = self.west {
            let other = &mut list[west];
            ensure_index_matches_and_apply("east", self.index, other.index, &mut other.east);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::room4_list::Room4List;

    #[test]
    fn empty_room_has_no_neighbors() {
        let index = RoomIndex::from(0).unwrap();
        let empty = Room4::new_empty(index, 0);
        assert!(empty.north().is_none());
        assert!(empty.south().is_none());
        assert!(empty.east().is_none());
        assert!(empty.west().is_none());
    }

    /// Indexes of a center room and its four neighbours.
    struct Cross {
        /// The center room, linked to all four neighbours.
        center: RoomIndex,
        /// The room north of the center.
        north: RoomIndex,
        /// The room south of the center.
        south: RoomIndex,
        /// The room east of the center.
        east: RoomIndex,
        /// The room west of the center.
        west: RoomIndex,
    }

    /// Builds a list with four rooms, then adds a center room that links to all four.
    fn build_cross() -> (Room4List<i32>, Cross) {
        let mut list = Room4List::default();
        let north = list.push_default(0);
        let south = list.push_default(1);
        let east = list.push_default(2);
        let west = list.push_default(3);

        let center = list.push_new(42, |room| {
            room.set_north(north);
            room.set_south(south);
            room.set_east(east);
            room.set_west(west);
        });

        let cross = Cross {
            center,
            north,
            south,
            east,
            west,
        };

        (list, cross)
    }

    /// Asserts that the room at `index` links only to `center`, through `door`, and has
    /// `walls` on its other three sides.
    fn assert_single_door(
        list: &Room4List<i32>,
        index: RoomIndex,
        center: RoomIndex,
        door: Door4,
        walls: Wall4,
    ) {
        let room = &list[index];
        let link = |side: Door4| (side == door).then_some(center);

        assert_eq!(room.index(), index);
        assert_eq!(room.north(), link(Door4::NORTH));
        assert_eq!(room.south(), link(Door4::SOUTH));
        assert_eq!(room.east(), link(Door4::EAST));
        assert_eq!(room.west(), link(Door4::WEST));
        assert_eq!(room.doors(), door);
        assert_eq!(room.walls(), walls);
    }

    #[test]
    fn center_room_links_to_all_four_neighbors() {
        let (list, cross) = build_cross();

        let center = &list[cross.center];
        assert_eq!(center.index(), cross.center);
        assert_eq!(center.north(), Some(cross.north));
        assert_eq!(center.south(), Some(cross.south));
        assert_eq!(center.east(), Some(cross.east));
        assert_eq!(center.west(), Some(cross.west));
        assert_eq!(center.doors(), Door4::ALL);
        assert_eq!(center.walls(), Wall4::NONE);
    }

    #[test]
    fn neighbors_link_back_to_center() {
        let (list, cross) = build_cross();
        let c = cross.center;

        assert_single_door(
            &list,
            cross.north,
            c,
            Door4::SOUTH,
            Wall4::NORTH + Wall4::EAST + Wall4::WEST,
        );
        assert_single_door(
            &list,
            cross.south,
            c,
            Door4::NORTH,
            Wall4::SOUTH + Wall4::EAST + Wall4::WEST,
        );
        assert_single_door(
            &list,
            cross.east,
            c,
            Door4::WEST,
            Wall4::NORTH + Wall4::SOUTH + Wall4::EAST,
        );
        assert_single_door(
            &list,
            cross.west,
            c,
            Door4::EAST,
            Wall4::NORTH + Wall4::SOUTH + Wall4::WEST,
        );
    }
}
