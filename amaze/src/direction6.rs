//! Sets of the six grid directions of a hexagonal cell.

/// A set of 6-connected (hexagonal) neighborhood directions in axial coordinates.
///
/// Each bit stands for one direction. A value can hold zero, one or several
/// directions. Only the lower six bits are used.
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Direction6(u8);

impl Direction6 {
    /// The east direction.
    pub const EAST: Self = Self(0b00_0001);
    /// The west direction.
    pub const WEST: Self = Self(0b00_0010);
    /// The northeast direction.
    pub const NE: Self = Self(0b00_0100);
    /// The northwest direction.
    pub const NW: Self = Self(0b00_1000);
    /// The southeast direction.
    pub const SE: Self = Self(0b01_0000);
    /// The southwest direction.
    pub const SW: Self = Self(0b10_0000);
    /// All directions.
    pub const ALL: Self = Self(0b11_1111);
    /// No direction.
    pub const NONE: Self = Self(0b00_0000);
    /// A bit mask used for obtaining valid values from arbitrary inputs.
    const MASK: u8 = Self::ALL.0;

    /// Tests whether this direction encodes a trivial (single) direction.
    #[must_use]
    pub fn is_trivial(&self) -> bool {
        matches!(
            *self,
            Self::EAST | Self::WEST | Self::NE | Self::NW | Self::SE | Self::SW
        )
    }

    /// Returns the direction that points the other way.
    ///
    /// Only a single direction has an opposite. For [`Self::NONE`] and for a
    /// combination of directions this returns [`Self::NONE`].
    #[inline]
    #[must_use]
    pub fn opposite(self) -> Self {
        match self {
            Self::EAST => Self::WEST,
            Self::WEST => Self::EAST,
            Self::NE => Self::SW,
            Self::SW => Self::NE,
            Self::NW => Self::SE,
            Self::SE => Self::NW,
            _ => Self::NONE,
        }
    }

    /// Converts a unit step in axial coordinates to its direction.
    ///
    /// `dq` is the step along the q axis and `dr` the step along the r axis.
    /// Returns `None` if the step does not reach a direct neighbor.
    #[inline]
    #[must_use]
    pub fn from_delta(dq: isize, dr: isize) -> Option<Self> {
        match (dq, dr) {
            (1, 0) => Some(Self::EAST),
            (-1, 0) => Some(Self::WEST),
            (1, -1) => Some(Self::NE),
            (0, -1) => Some(Self::NW),
            (0, 1) => Some(Self::SE),
            (-1, 1) => Some(Self::SW),
            _ => None,
        }
    }

    /// The six single directions, in bit order.
    pub const CARDINALS: [Self; 6] = [
        Self::EAST,
        Self::WEST,
        Self::NE,
        Self::NW,
        Self::SE,
        Self::SW,
    ];
}

direction_set!(
    Direction6,
    "direction6::Direction6",
    Direction6Iterator,
    6,
    [EAST => "E", WEST => "W", NE => "NE", NW => "NW", SE => "SE", SW => "SW"]
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_none() {
        assert_eq!(Direction6::default(), Direction6::NONE);
        assert!(Direction6::default().is_none());
        assert_eq!(*Direction6::default(), 0);
    }

    #[test]
    fn all_contains_all_directions() {
        assert!(Direction6::ALL.contains(Direction6::EAST));
        assert!(Direction6::ALL.contains(Direction6::WEST));
        assert!(Direction6::ALL.contains(Direction6::NE));
        assert!(Direction6::ALL.contains(Direction6::NW));
        assert!(Direction6::ALL.contains(Direction6::SE));
        assert!(Direction6::ALL.contains(Direction6::SW));

        assert!(Direction6::ALL.contains(Direction6::NONE));
        assert!(Direction6::ALL.contains(Direction6::ALL));
        assert!(Direction6::ALL.is_all());

        assert_eq!(*Direction6::ALL, 0b11_1111);
    }

    #[test]
    fn any_direction_is_not_none() {
        assert!(!Direction6::EAST.is_none());
        assert!(!Direction6::WEST.is_none());
        assert!(!Direction6::NE.is_none());
        assert!(!Direction6::NW.is_none());
        assert!(!Direction6::SE.is_none());
        assert!(!Direction6::SW.is_none());
    }

    #[test]
    fn all_directions_is_all() {
        assert!(Direction6::ALL.is_all());
    }

    #[test]
    fn any_direction_is_not_all() {
        assert!(!Direction6::EAST.is_all());
        assert!(!Direction6::WEST.is_all());
        assert!(!Direction6::NE.is_all());
        assert!(!Direction6::NW.is_all());
        assert!(!Direction6::SE.is_all());
        assert!(!Direction6::SW.is_all());
        assert!(!Direction6::NONE.is_all());
    }

    #[test]
    fn add_combines_directions() {
        let direction = Direction6::EAST + Direction6::WEST;
        assert!(direction.contains(Direction6::EAST));
        assert!(direction.contains(Direction6::WEST));
        assert!(!direction.contains(Direction6::NE));
    }

    #[test]
    fn sub_removes_directions() {
        let direction = Direction6::ALL - Direction6::NE - Direction6::NW;
        assert!(direction.contains(Direction6::EAST));
        assert!(direction.contains(Direction6::WEST));
        assert!(!direction.contains(Direction6::NE));
        assert!(!direction.contains(Direction6::NW));
    }

    #[test]
    fn include_combines_directions() {
        let mut direction = Direction6::NONE;
        direction
            .include(Direction6::EAST)
            .include(Direction6::WEST);
        assert_eq!(direction, Direction6::EAST + Direction6::WEST);
    }

    #[test]
    fn add_assign_combines_directions() {
        let mut direction = Direction6::NONE;
        direction += Direction6::EAST;
        direction += Direction6::WEST;
        assert!(direction.contains(Direction6::EAST));
        assert!(direction.contains(Direction6::WEST));
        assert!(!direction.contains(Direction6::NE));
    }

    #[test]
    fn sub_assign_removes_directions() {
        let mut direction = Direction6::ALL;
        direction -= Direction6::NE;
        direction -= Direction6::NW;
        assert!(direction.contains(Direction6::EAST));
        assert!(direction.contains(Direction6::WEST));
        assert!(!direction.contains(Direction6::NE));
        assert!(!direction.contains(Direction6::NW));
    }

    #[test]
    fn remove_removes_directions() {
        let mut direction = Direction6::ALL;
        direction.remove(Direction6::NE).remove(Direction6::NW);
        assert_eq!(
            direction,
            Direction6::EAST + Direction6::WEST + Direction6::SE + Direction6::SW
        );
    }

    #[test]
    fn into_iter_for_all_enumerates_all() {
        let dirs: Vec<_> = Direction6::ALL.into_iter().collect();
        assert!(dirs.contains(&Direction6::EAST));
        assert!(dirs.contains(&Direction6::WEST));
        assert!(dirs.contains(&Direction6::NE));
        assert!(dirs.contains(&Direction6::NW));
        assert!(dirs.contains(&Direction6::SE));
        assert!(dirs.contains(&Direction6::SW));
    }

    #[test]
    fn into_iter_for_combination_enumerates_contained() {
        let dirs: Vec<_> = (Direction6::EAST + Direction6::SW).into_iter().collect();
        assert!(dirs.contains(&Direction6::EAST));
        assert!(dirs.contains(&Direction6::SW));
        assert!(!dirs.contains(&Direction6::WEST));
        assert!(!dirs.contains(&Direction6::NE));
    }

    #[test]
    fn debug_lists_directions() {
        assert_eq!(format!("{:?}", Direction6::NONE), "0b000000 (none)");
        assert_eq!(format!("{:?}", Direction6::ALL), "0b111111 (EWNENWSESW)");
        assert_eq!(format!("{:?}", Direction6::EAST), "0b000001 (E)");
        assert_eq!(format!("{:?}", Direction6::WEST), "0b000010 (W)");
        assert_eq!(format!("{:?}", Direction6::NE), "0b000100 (NE)");
        assert_eq!(format!("{:?}", Direction6::NW), "0b001000 (NW)");
        assert_eq!(format!("{:?}", Direction6::SE), "0b010000 (SE)");
        assert_eq!(format!("{:?}", Direction6::SW), "0b100000 (SW)");
    }

    #[test]
    fn not_all_is_none() {
        assert_eq!(!Direction6::ALL, Direction6::NONE);
    }

    #[test]
    fn not_inverts_selection() {
        assert_eq!(
            !(Direction6::EAST + Direction6::WEST),
            Direction6::NE + Direction6::NW + Direction6::SE + Direction6::SW
        );
    }

    #[test]
    fn is_trivial_works() {
        assert!(Direction6::EAST.is_trivial());
        assert!(Direction6::WEST.is_trivial());
        assert!(Direction6::NE.is_trivial());
        assert!(Direction6::NW.is_trivial());
        assert!(Direction6::SE.is_trivial());
        assert!(Direction6::SW.is_trivial());

        assert!(!Direction6::NONE.is_trivial());
        assert!(!Direction6::ALL.is_trivial());
        assert!(!(Direction6::EAST + Direction6::NE).is_trivial());
    }

    #[test]
    fn opposite_works() {
        assert_eq!(Direction6::EAST.opposite(), Direction6::WEST);
        assert_eq!(Direction6::WEST.opposite(), Direction6::EAST);
        assert_eq!(Direction6::NE.opposite(), Direction6::SW);
        assert_eq!(Direction6::SW.opposite(), Direction6::NE);
        assert_eq!(Direction6::NW.opposite(), Direction6::SE);
        assert_eq!(Direction6::SE.opposite(), Direction6::NW);
        assert_eq!(Direction6::NONE.opposite(), Direction6::NONE);
        assert_eq!(Direction6::ALL.opposite(), Direction6::NONE);
    }

    #[test]
    fn from_delta_works() {
        assert_eq!(Direction6::from_delta(1, 0), Some(Direction6::EAST));
        assert_eq!(Direction6::from_delta(-1, 0), Some(Direction6::WEST));
        assert_eq!(Direction6::from_delta(1, -1), Some(Direction6::NE));
        assert_eq!(Direction6::from_delta(0, -1), Some(Direction6::NW));
        assert_eq!(Direction6::from_delta(0, 1), Some(Direction6::SE));
        assert_eq!(Direction6::from_delta(-1, 1), Some(Direction6::SW));
        assert_eq!(Direction6::from_delta(0, 0), None);
        assert_eq!(Direction6::from_delta(2, 0), None);
    }

    #[test]
    fn join_works() {
        let direction = Direction6::EAST.join(Direction6::WEST).join(Direction6::NE);
        assert!(direction.contains(Direction6::EAST));
        assert!(direction.contains(Direction6::WEST));
        assert!(direction.contains(Direction6::NE));
        assert!(!direction.contains(Direction6::NW));
    }
}
