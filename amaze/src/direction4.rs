//! Sets of the four grid directions of a square cell.

/// A set of 4-connected (Von Neumann) neighborhood directions.
///
/// Each bit stands for one direction. A value can hold zero, one or several
/// directions. Only the lower four bits are used.
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Direction4(u8);

impl Direction4 {
    /// The north/up direction.
    pub const NORTH: Self = Self(0b0001);
    /// The south/down direction.
    pub const SOUTH: Self = Self(0b0010);
    /// The east/right direction.
    pub const EAST: Self = Self(0b0100);
    /// The west/left direction.
    pub const WEST: Self = Self(0b1000);
    /// All directions.
    pub const ALL: Self = Self(0b1111);
    /// No direction.
    pub const NONE: Self = Self(0b0000);
    /// A bit mask used for obtaining valid values from arbitrary inputs.
    const MASK: u8 = Self::ALL.0;

    /// Tests whether this direction encodes a trivial direction.
    ///
    /// ## Example
    /// ```
    /// use amaze::direction4::Direction4;
    /// assert!(Direction4::NORTH.is_trivial());
    /// assert!(!Direction4::ALL.is_trivial());
    /// assert!(!Direction4::NONE.is_trivial());
    /// ```
    #[must_use]
    pub fn is_trivial(&self) -> bool {
        matches!(*self, Self::NORTH | Self::SOUTH | Self::EAST | Self::WEST)
    }

    /// Returns the direction that points the other way.
    ///
    /// Only a single direction has an opposite. For [`Self::NONE`] and for a
    /// combination of directions this returns [`Self::NONE`].
    #[inline]
    #[must_use]
    pub fn opposite(self) -> Self {
        match self {
            Self::NORTH => Self::SOUTH,
            Self::SOUTH => Self::NORTH,
            Self::EAST => Self::WEST,
            Self::WEST => Self::EAST,
            _ => Self::NONE,
        }
    }

    /// Converts a unit step on the grid to its direction.
    ///
    /// The y axis points down, so `dy = -1` is north. Returns `None` if the
    /// step is not exactly one cell along one axis.
    #[inline]
    #[must_use]
    pub fn from_delta(dx: isize, dy: isize) -> Option<Self> {
        match (dx, dy) {
            (0, -1) => Some(Self::NORTH),
            (0, 1) => Some(Self::SOUTH),
            (1, 0) => Some(Self::EAST),
            (-1, 0) => Some(Self::WEST),
            _ => None,
        }
    }

    /// The four single directions in clockwise order, from north.
    pub const CARDINALS: [Self; 4] = [Self::NORTH, Self::EAST, Self::SOUTH, Self::WEST];
}

direction_set!(
    Direction4,
    "direction4::Direction4",
    Direction4Iterator,
    4,
    [NORTH => "N", SOUTH => "S", EAST => "E", WEST => "W"]
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_none() {
        assert_eq!(Direction4::default(), Direction4::NONE);
        assert!(Direction4::default().is_none());
        assert_eq!(*Direction4::default(), 0);
    }

    #[test]
    fn all_contains_all_directions() {
        assert!(Direction4::ALL.contains(Direction4::NORTH));
        assert!(Direction4::ALL.contains(Direction4::SOUTH));
        assert!(Direction4::ALL.contains(Direction4::EAST));
        assert!(Direction4::ALL.contains(Direction4::WEST));

        assert!(Direction4::ALL.contains(Direction4::NONE));
        assert!(Direction4::ALL.contains(Direction4::ALL));
        assert!(Direction4::ALL.is_all());

        assert_eq!(*Direction4::ALL, 0b1111);
    }

    #[test]
    fn any_direction_is_not_none() {
        assert!(!Direction4::NORTH.is_none());
        assert!(!Direction4::SOUTH.is_none());
        assert!(!Direction4::EAST.is_none());
        assert!(!Direction4::WEST.is_none());
    }

    #[test]
    fn all_directions_is_all() {
        assert!(Direction4::ALL.is_all());
    }

    #[test]
    fn any_direction_is_not_all() {
        assert!(!Direction4::NORTH.is_all());
        assert!(!Direction4::SOUTH.is_all());
        assert!(!Direction4::EAST.is_all());
        assert!(!Direction4::WEST.is_all());
        assert!(!Direction4::NONE.is_all());
    }

    #[test]
    fn add_combines_directions() {
        let direction = Direction4::NORTH + Direction4::SOUTH;
        assert!(direction.contains(Direction4::NORTH));
        assert!(direction.contains(Direction4::SOUTH));
        assert!(!direction.contains(Direction4::EAST));
        assert!(!direction.contains(Direction4::WEST));
    }

    #[test]
    fn sub_removes_directions() {
        let direction = Direction4::ALL - Direction4::EAST - Direction4::WEST;
        assert!(direction.contains(Direction4::NORTH));
        assert!(direction.contains(Direction4::SOUTH));
        assert!(!direction.contains(Direction4::EAST));
        assert!(!direction.contains(Direction4::WEST));
    }

    #[test]
    fn include_combines_directions() {
        let mut direction = Direction4::NONE;
        direction
            .include(Direction4::NORTH)
            .include(Direction4::SOUTH);
        assert_eq!(direction, Direction4::NORTH + Direction4::SOUTH);
    }

    #[test]
    fn add_assign_combines_directions() {
        let mut direction = Direction4::NONE;
        direction += Direction4::NORTH;
        direction += Direction4::SOUTH;
        assert!(direction.contains(Direction4::NORTH));
        assert!(direction.contains(Direction4::SOUTH));
        assert!(!direction.contains(Direction4::EAST));
        assert!(!direction.contains(Direction4::WEST));
    }

    #[test]
    fn sub_assign_removes_directions() {
        let mut direction = Direction4::ALL;
        direction -= Direction4::EAST;
        direction -= Direction4::WEST;
        assert!(direction.contains(Direction4::NORTH));
        assert!(direction.contains(Direction4::SOUTH));
        assert!(!direction.contains(Direction4::EAST));
        assert!(!direction.contains(Direction4::WEST));
    }

    #[test]
    fn remove_removes_directions() {
        let mut direction = Direction4::ALL;
        direction.remove(Direction4::EAST).remove(Direction4::WEST);
        assert_eq!(direction, Direction4::NORTH + Direction4::SOUTH);
    }

    #[test]
    fn into_iter_for_all_enumerates_all() {
        let dirs: Vec<_> = Direction4::ALL.into_iter().collect();
        assert!(dirs.contains(&Direction4::NORTH));
        assert!(dirs.contains(&Direction4::SOUTH));
        assert!(dirs.contains(&Direction4::EAST));
        assert!(dirs.contains(&Direction4::WEST));
    }

    #[test]
    fn into_iter_for_combination_enumerates_contained() {
        let dirs: Vec<_> = (Direction4::NORTH + Direction4::WEST).into_iter().collect();
        assert!(dirs.contains(&Direction4::NORTH));
        assert!(dirs.contains(&Direction4::WEST));
        assert!(!dirs.contains(&Direction4::SOUTH));
        assert!(!dirs.contains(&Direction4::EAST));
    }

    #[test]
    fn debug_lists_directions() {
        assert_eq!(format!("{:?}", Direction4::NONE), "0b0000 (none)");
        assert_eq!(format!("{:?}", Direction4::ALL), "0b1111 (NSEW)");
        assert_eq!(format!("{:?}", Direction4::NORTH), "0b0001 (N)");
        assert_eq!(format!("{:?}", Direction4::SOUTH), "0b0010 (S)");
        assert_eq!(format!("{:?}", Direction4::EAST), "0b0100 (E)");
        assert_eq!(format!("{:?}", Direction4::WEST), "0b1000 (W)");

        assert_eq!(
            format!("{:?}", Direction4::NORTH + Direction4::EAST),
            "0b0101 (NE)"
        );
        assert_eq!(
            format!(
                "{:?}",
                Direction4::NORTH + Direction4::EAST + Direction4::WEST
            ),
            "0b1101 (NEW)"
        );
    }

    #[test]
    fn not_all_is_none() {
        assert_eq!(!Direction4::ALL, Direction4::NONE);
    }

    #[test]
    fn not_inverts_selection() {
        assert_eq!(
            !(Direction4::NORTH + Direction4::SOUTH),
            Direction4::WEST + Direction4::EAST
        );
    }

    #[test]
    fn is_trivial_work() {
        assert!(Direction4::NORTH.is_trivial());
        assert!(Direction4::SOUTH.is_trivial());
        assert!(Direction4::EAST.is_trivial());
        assert!(Direction4::WEST.is_trivial());

        assert!(!Direction4::NONE.is_trivial());
        assert!(!Direction4::ALL.is_trivial());
        assert!(!(Direction4::NORTH + Direction4::EAST).is_trivial());
    }
}
