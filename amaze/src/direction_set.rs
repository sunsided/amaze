//! The set operations, iterator and debug output shared by
//! [`Direction4`](crate::direction4::Direction4) and
//! [`Direction6`](crate::direction6::Direction6).

/// Implements a set of directions on `$name`, a `u8` newtype of one bit per direction
/// that defines the `ALL`, `NONE` and `CARDINALS` constants and a private `MASK`.
///
/// `$path` is the type's path below `amaze`, for the examples; `$iter` names the
/// iterator over the directions in a set; `$bits` is the number of directions, and
/// `$direction => $label` lists them in bit order for the debug output.
macro_rules! direction_set {
    (
        $name:ident,
        $path:literal,
        $iter:ident,
        $bits:literal,
        [$($direction:ident => $label:literal),+ $(,)?]
    ) => {
        impl $name {
            /// Creates a set from a stored byte and drops the bits that name no direction.
            #[cfg(any(feature = "binary-format", feature = "json-format"))]
            #[inline]
            pub(crate) fn from_bits(byte: u8) -> Self {
                Self(byte & Self::MASK)
            }

            /// Tests whether this direction value "contains" a specified set of directions.
            ///
            /// ## Example
            /// ```
            #[doc = concat!("use amaze::", $path, " as Direction;")]
            /// let first = Direction::CARDINALS[0];
            /// assert!(Direction::ALL.contains(first));
            /// assert!(first.contains(first));
            /// assert!(!first.contains(Direction::CARDINALS[1]));
            /// assert!(!Direction::NONE.contains(first));
            /// ```
            #[inline]
            pub fn contains(&self, other: $name) -> bool {
                self.0 & other.0 == other.0
            }

            /// Tests whether this direction encodes "all" directions.
            ///
            /// ## Example
            /// ```
            #[doc = concat!("use amaze::", $path, " as Direction;")]
            /// assert!(Direction::ALL.is_all());
            /// assert!(!Direction::CARDINALS[0].is_all());
            /// assert!(!Direction::NONE.is_all());
            /// ```
            #[inline]
            pub fn is_all(&self) -> bool {
                self.0 == Self::ALL.0
            }

            /// Tests whether this direction encodes "no" directions.
            ///
            /// ## Example
            /// ```
            #[doc = concat!("use amaze::", $path, " as Direction;")]
            /// assert!(Direction::NONE.is_none());
            /// assert!(!Direction::CARDINALS[0].is_none());
            /// ```
            #[inline]
            pub fn is_none(&self) -> bool {
                self.0 == Self::NONE.0
            }

            /// Adds a new direction to this value.
            ///
            /// ## Example
            /// ```
            #[doc = concat!("use amaze::", $path, " as Direction;")]
            /// let mut direction = Direction::NONE;
            /// for cardinal in Direction::CARDINALS {
            ///     direction.include(cardinal);
            /// }
            /// assert_eq!(direction, Direction::ALL);
            /// ```
            #[inline]
            pub fn include(&mut self, rhs: Self) -> &mut Self {
                *self += rhs;
                self
            }

            /// Removes a direction from this value.
            ///
            /// ## Example
            /// ```
            #[doc = concat!("use amaze::", $path, " as Direction;")]
            /// let mut direction = Direction::ALL;
            /// for cardinal in Direction::CARDINALS {
            ///     direction.remove(cardinal);
            /// }
            /// assert_eq!(direction, Direction::NONE);
            /// ```
            #[inline]
            pub fn remove(&mut self, rhs: Self) -> &mut Self {
                *self -= rhs;
                self
            }

            /// Joins two direction values
            ///
            /// ## Example
            /// ```
            #[doc = concat!("use amaze::", $path, " as Direction;")]
            /// let direction = Direction::CARDINALS
            ///     .into_iter()
            ///     .fold(Direction::NONE, Direction::join);
            /// assert_eq!(direction, Direction::ALL);
            /// ```
            #[inline]
            #[must_use]
            pub const fn join(self, rhs: Self) -> Self {
                Self(self.0 | rhs.0)
            }
        }

        impl Default for $name {
            #[inline]
            fn default() -> Self {
                Self::NONE
            }
        }

        impl core::ops::Add for $name {
            type Output = Self;

            /// Joins two direction values.
            ///
            /// ## Example
            /// ```
            #[doc = concat!("use amaze::", $path, " as Direction;")]
            /// let direction = Direction::CARDINALS.into_iter().fold(Direction::NONE, |a, b| a + b);
            /// assert_eq!(direction, Direction::ALL);
            /// ```
            #[inline]
            #[expect(
                clippy::suspicious_arithmetic_impl,
                reason = "the sum of two direction sets is their union, a bitwise or"
            )]
            fn add(self, rhs: Self) -> Self::Output {
                Self(self.0 | rhs.0)
            }
        }

        impl core::ops::AddAssign for $name {
            /// Joins two direction values while assigning.
            ///
            /// ## Example
            /// ```
            #[doc = concat!("use amaze::", $path, " as Direction;")]
            /// let mut direction = Direction::NONE;
            /// for cardinal in Direction::CARDINALS {
            ///     direction += cardinal;
            /// }
            /// assert_eq!(direction, Direction::ALL);
            /// ```
            #[inline]
            #[expect(
                clippy::suspicious_op_assign_impl,
                reason = "adding a direction set is a union, a bitwise or"
            )]
            fn add_assign(&mut self, rhs: Self) {
                self.0 |= rhs.0;
            }
        }

        impl core::ops::Sub for $name {
            type Output = Self;

            /// Removes a direction value from a direction.
            ///
            /// ## Example
            /// ```
            #[doc = concat!("use amaze::", $path, " as Direction;")]
            /// let direction = Direction::CARDINALS.into_iter().fold(Direction::ALL, |a, b| a - b);
            /// assert_eq!(direction, Direction::NONE);
            /// ```
            #[inline]
            fn sub(self, rhs: Self) -> Self::Output {
                Self((self.0 & !rhs.0) & Self::MASK)
            }
        }

        impl core::ops::SubAssign for $name {
            /// Removes a direction value from a direction while assigning.
            ///
            /// ## Example
            /// ```
            #[doc = concat!("use amaze::", $path, " as Direction;")]
            /// let mut direction = Direction::ALL;
            /// for cardinal in Direction::CARDINALS {
            ///     direction -= cardinal;
            /// }
            /// assert_eq!(direction, Direction::NONE);
            /// ```
            #[inline]
            fn sub_assign(&mut self, rhs: Self) {
                self.0 = (self.0 & !rhs.0) & Self::MASK;
            }
        }

        impl core::ops::Not for $name {
            type Output = $name;

            /// Negates a direction value.
            ///
            /// ## Example
            /// ```
            #[doc = concat!("use amaze::", $path, " as Direction;")]
            /// assert_eq!(!Direction::ALL, Direction::NONE);
            /// assert_eq!(!Direction::NONE, Direction::ALL);
            /// ```
            fn not(self) -> Self::Output {
                Self((!self.0) & Self::MASK)
            }
        }

        impl core::ops::Deref for $name {
            type Target = u8;

            /// Gets the byte representation of a direction.
            ///
            /// ## Example
            /// ```
            #[doc = concat!("use amaze::", $path, " as Direction;")]
            #[doc = concat!("assert_eq!(Direction::ALL.count_ones(), ", stringify!($bits), ");")]
            /// assert_eq!(*Direction::NONE, 0u8);
            /// ```
            #[inline]
            fn deref(&self) -> &Self::Target {
                &self.0
            }
        }

        /// The single directions of a set, in bit order.
        pub struct $iter {
            /// The set to enumerate.
            direction: $name,
            /// The bit index to test next; the iterator ends at `$bits`.
            step: u8,
        }

        impl Iterator for $iter {
            type Item = $name;

            fn next(&mut self) -> Option<Self::Item> {
                while self.step < $bits {
                    let current = $name(1 << self.step);
                    self.step += 1;
                    if self.direction.contains(current) {
                        return Some(current);
                    }
                }

                None
            }
        }

        impl IntoIterator for $name {
            type Item = $name;
            type IntoIter = $iter;

            fn into_iter(self) -> Self::IntoIter {
                $iter {
                    direction: self,
                    step: 0,
                }
            }
        }

        impl core::fmt::Debug for $name {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                write!(f, "0b{:0width$b} ", self.0, width = $bits)?;

                if *self == Self::NONE {
                    return write!(f, "(none)");
                }

                write!(f, "(")?;
                $(
                    if self.contains(Self::$direction) {
                        write!(f, $label)?;
                    }
                )+
                write!(f, ")")
            }
        }
    };
}
