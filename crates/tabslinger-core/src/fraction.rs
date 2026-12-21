//! Exact musical time: fractions of a whole note, and note lengths with dots.

use num_rational::Rational64;

/// An exact amount of musical time, in whole notes. Always reduced.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Fraction(Rational64);

impl Fraction {
    pub const ZERO: Self = Self(Rational64::ZERO);

    /// `numerator / denominator` of a whole note. The denominator must be positive.
    pub fn new(numerator: i64, denominator: i64) -> Self {
        assert!(denominator > 0, "a fraction needs a positive denominator");
        Self(Rational64::new(numerator, denominator))
    }

    /// The value as a float. Only layout spacing needs this; time arithmetic stays exact.
    pub fn as_f64(self) -> f64 {
        *self.0.numer() as f64 / *self.0.denom() as f64
    }
}

impl std::ops::Add for Fraction {
    type Output = Self;

    fn add(self, rhs: Self) -> Self {
        Self(self.0 + rhs.0)
    }
}

impl std::ops::Sub for Fraction {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self {
        Self(self.0 - rhs.0)
    }
}

/// A note length: the undotted length plus augmentation dots. An eighth-note triplet member
/// has base 1/12.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Duration {
    pub base: Fraction,
    pub dots: u8,
}

impl Duration {
    pub const MAX_DOTS: u8 = 3;

    /// An undotted length of `1 / denominator` of a whole note.
    pub fn plain(denominator: i64) -> Self {
        Self {
            base: Fraction::new(1, denominator),
            dots: 0,
        }
    }

    /// The exact sounding length: each dot adds half of the length before it.
    pub fn length(self) -> Fraction {
        assert!(self.dots <= Self::MAX_DOTS, "at most three dots");
        let halves = 1_i64 << self.dots;
        Fraction(self.base.0 * Rational64::new(2 * halves - 1, halves))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractions_reduce_to_lowest_terms() {
        assert_eq!(Fraction::new(2, 4), Fraction::new(1, 2));
        assert_eq!(Fraction::new(6, 12), Fraction::new(1, 2));
        assert_eq!(Fraction::ZERO, Fraction::new(0, 5));
        assert_eq!(Fraction::new(1, 2).as_f64(), 0.5);
    }

    #[test]
    fn fractions_add_and_subtract_exactly() {
        assert_eq!(
            Fraction::new(1, 4) + Fraction::new(1, 8),
            Fraction::new(3, 8)
        );
        assert_eq!(
            Fraction::new(1, 2) - Fraction::new(1, 8),
            Fraction::new(3, 8)
        );
        assert_eq!(Fraction::new(1, 4) - Fraction::new(1, 4), Fraction::ZERO);
    }

    #[test]
    fn dots_add_half_of_the_previous_length() {
        let quarter = Duration::plain(4);
        assert_eq!(quarter.length(), Fraction::new(1, 4));
        assert_eq!(
            Duration {
                base: Fraction::new(1, 4),
                dots: 1
            }
            .length(),
            Fraction::new(3, 8)
        );
        assert_eq!(
            Duration {
                base: Fraction::new(1, 4),
                dots: 2
            }
            .length(),
            Fraction::new(7, 16)
        );
    }

    #[test]
    fn three_triplet_eighths_equal_a_quarter() {
        let triplet = Duration::plain(12).length();
        assert_eq!(triplet, Fraction::new(1, 12));
        assert_eq!(triplet + triplet + triplet, Fraction::new(1, 4));
    }
}
