//! Storage for [`Room4`] cells, addressed by stable non-zero
//! [`RoomIndex`] values.

use crate::prelude_alloc::*;
use crate::room4::Room4;
use core::fmt::{Debug, Display, Formatter};
use core::num::NonZeroUsize;
use core::ops::{Deref, Index, IndexMut};

/// An index for addressing the room in the room list.
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct RoomIndex(NonZeroUsize);

/// A maze as a flat list of rooms that link to their neighbours by [`RoomIndex`].
///
/// Each room carries a `Tag` of user data. The list only grows: a [`RoomIndex`] stays valid
/// for the life of the list.
#[derive(Debug)]
pub struct Room4List<Tag = ()> {
    /// The rooms in insertion order. The room at position `i` has the index `i`.
    rooms: Vec<Room4<Tag>>,
}

impl<Tag> Default for Room4List<Tag> {
    fn default() -> Self {
        Self { rooms: Vec::new() }
    }
}

/// Keeps the neighbour links of a room list symmetric.
pub(crate) trait EnsureIndexConsistency<Tag> {
    /// Verifies and ensures that neighbor indexes are correctly set in the list.
    fn propagate_index_to_neighbors(&self, list: &mut Room4List<Tag>);
}

impl<Tag> Room4List<Tag> {
    /// Adds a new, empty room to the list.
    ///
    /// ## Arguments
    /// * `tag` - The tag to pass to the room.
    ///
    /// ## Returns
    /// The index of the newly created room.
    pub fn push_default(&mut self, tag: Tag) -> RoomIndex {
        self.push_new(tag, |_| {})
    }

    /// Adds a new room to the list and configures it.
    ///
    /// ## Remarks
    /// This method ensures that all neighboring indexes are correctly configured.
    ///
    /// ## Arguments
    /// * `tag` - The tag to pass to the room.
    /// * `f` - A function to configure the room after creation.
    ///
    /// ## Returns
    /// The index of the newly created room.
    pub fn push_new<F>(&mut self, tag: Tag, f: F) -> RoomIndex
    where
        F: FnOnce(&mut Room4<Tag>),
    {
        // SAFETY:
        // By increasing the current size of the index by 1,
        // the resulting value is always nonzero.
        let index = RoomIndex(NonZeroUsize::MIN.saturating_add(self.rooms.len()));

        let mut room = Room4::new_empty(index, tag);
        f(&mut room);

        // Update indexes in all neighbors.
        if room.has_neighbors() {
            room.propagate_index_to_neighbors(self);
        }

        self.rooms.push(room);
        index
    }

    /// Returns the number of rooms in this list.
    #[must_use]
    pub fn len(&self) -> usize {
        self.rooms.len()
    }

    /// Indicates whether this list is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rooms.is_empty()
    }

    /// Returns the room at `index`, or `None` if `index` is not in this list.
    #[must_use]
    pub fn get(&self, index: RoomIndex) -> Option<&Room4<Tag>> {
        let index = (*index).get() - 1;
        self.rooms.get(index)
    }

    /// Returns the room at `index` for change, or `None` if `index` is not in this list.
    pub fn get_mut(&mut self, index: RoomIndex) -> Option<&mut Room4<Tag>> {
        let index = (*index).get() - 1;
        self.rooms.get_mut(index)
    }

    /// Returns an iterator over the rooms, in index order.
    pub fn iter(&self) -> core::slice::Iter<'_, Room4<Tag>> {
        self.rooms.iter()
    }

    /// Returns an iterator over the rooms for change, in index order.
    pub fn iter_mut(&mut self) -> core::slice::IterMut<'_, Room4<Tag>> {
        self.rooms.iter_mut()
    }
}

impl<Tag> Index<RoomIndex> for Room4List<Tag> {
    type Output = Room4<Tag>;

    fn index(&self, index: RoomIndex) -> &Self::Output {
        let index = (*index).get() - 1;
        &self.rooms[index]
    }
}

impl<Tag> Index<usize> for Room4List<Tag> {
    type Output = Room4<Tag>;

    fn index(&self, index: usize) -> &Self::Output {
        &self.rooms[index]
    }
}

impl<Tag> IndexMut<RoomIndex> for Room4List<Tag> {
    fn index_mut(&mut self, index: RoomIndex) -> &mut Self::Output {
        let index = (*index).get() - 1;
        &mut self.rooms[index]
    }
}

impl<Tag> IndexMut<usize> for Room4List<Tag> {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        &mut self.rooms[index]
    }
}

impl<'a, Tag> IntoIterator for &'a Room4List<Tag> {
    type Item = &'a Room4<Tag>;
    type IntoIter = core::slice::Iter<'a, Room4<Tag>>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, Tag> IntoIterator for &'a mut Room4List<Tag> {
    type Item = &'a mut Room4<Tag>;
    type IntoIter = core::slice::IterMut<'a, Room4<Tag>>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl RoomIndex {
    /// Creates the index of the room at the zero-based position `value`.
    ///
    /// Returns `None` for `usize::MAX`, because the index stores `value + 1`.
    pub fn from(value: usize) -> Option<RoomIndex> {
        if value == usize::MAX {
            return None;
        }
        NonZeroUsize::new(value + 1).map(RoomIndex)
    }

    /// Returns the zero-based position of the room in its list.
    #[inline]
    #[must_use]
    pub fn as_usize(self) -> usize {
        self.0.get() - 1
    }
}

impl Deref for RoomIndex {
    type Target = NonZeroUsize;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Debug for RoomIndex {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}", self.0.get() - 1)
    }
}

impl Display for RoomIndex {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        write!(f, "{self:?}")
    }
}

/// An owning iterator over the rooms of a [`Room4List`], in index order.
pub struct Room4ListIntoIterator<Tag> {
    /// The remaining rooms.
    iter: alloc::vec::IntoIter<Room4<Tag>>,
}

impl<Tag> Iterator for Room4ListIntoIterator<Tag> {
    type Item = Room4<Tag>;

    fn next(&mut self) -> Option<Self::Item> {
        self.iter.next()
    }
}

impl<Tag> IntoIterator for Room4List<Tag> {
    type Item = Room4<Tag>;
    type IntoIter = Room4ListIntoIterator<Tag>;

    fn into_iter(self) -> Self::IntoIter {
        Self::IntoIter {
            iter: self.rooms.into_iter(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_returns_some() {
        let mut list = Room4List::default();
        let idx_a = list.push_default("a");
        let idx_b = list.push_default("b");
        assert_eq!(list.get(idx_a).unwrap().tag, "a");
        assert_eq!(list.get(idx_b).unwrap().tag, "b");
    }

    #[test]
    fn index_returns_some() {
        let mut list = Room4List::default();
        let idx_a = list.push_default("a");
        let idx_b = list.push_default("b");
        assert_ne!(idx_a, idx_b);

        // index via RoomIndex
        assert_eq!(list[idx_a].tag, "a");
        assert_eq!(list[idx_b].tag, "b");

        // index via usize
        assert_eq!(list[0].tag, "a");
        assert_eq!(list[1].tag, "b");
    }

    #[test]
    fn get_mut_returns_some() {
        let mut list = Room4List::default();
        let idx_a = list.push_default("a");
        let idx_b = list.push_default("b");
        assert_eq!(list.get_mut(idx_a).unwrap().tag, "a");
        assert_eq!(list.get_mut(idx_b).unwrap().tag, "b");
    }

    #[test]
    fn index_mut_returns_some() {
        let mut list = Room4List::default();
        let idx_a = list.push_default("a");
        let idx_b = list.push_default("b");

        // index via RoomIndex
        let room_a = &mut list[idx_a];
        assert_eq!(room_a.tag, "a");
        let room_b = &mut list[idx_b];
        assert_eq!(room_b.tag, "b");

        // index via usize
        let room_a = &mut list[0];
        assert_eq!(room_a.tag, "a");
        let room_b = &mut list[1];
        assert_eq!(room_b.tag, "b");
    }

    #[test]
    fn get_with_invalid_index_returns_none() {
        let mut list = Room4List::default();
        let _ = list.push_default("a");

        let invalid_idx = RoomIndex(NonZeroUsize::MIN.saturating_add(1));
        assert!(list.get(invalid_idx).is_none());
    }
}
