//! Exact musical time: fractions of a whole note, and note lengths with dots.

use std::borrow::Cow;

use num_rational::Ratio;
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::Tuplets;

/// An exact amount of musical time, in whole notes. Always reduced.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Fraction(Ratio<i128>);

/// Every position note values reach is a multiple of 1/TIME_GRID: 2^10 (1/128 with three
/// dots) times lcm(1..=32) (tuplets). The terms are i128, so sums on this grid cannot
/// overflow; with i64, one long tuplet beat after a fine position already could.
const TIME_GRID: i128 = 1024 * TUPLET_GRID;

/// lcm(1..=32).
const TUPLET_GRID: i128 = 144_403_552_893_600;

/// The longest gap: 32 whole notes.
const MAX_BASE: i128 = 32;

impl Fraction {
    pub const ZERO: Self = Self(Ratio::new_raw(0, 1));

    /// `numerator / denominator` of a whole note. The denominator must be positive.
    pub fn new(numerator: i64, denominator: i64) -> Self {
        assert!(denominator > 0, "a fraction needs a positive denominator");
        Self(Ratio::new(numerator.into(), denominator.into()))
    }

    /// The value as a float. Only layout spacing needs this; time arithmetic stays exact.
    pub fn as_f64(self) -> f64 {
        *self.0.numer() as f64 / *self.0.denom() as f64
    }

    pub fn numer(self) -> i128 {
        *self.0.numer()
    }

    pub fn denom(self) -> i128 {
        *self.0.denom()
    }

    /// True for 1, 1/2, 1/4, ... 1/128: the lengths a plain note value can have.
    pub fn is_note_value(self) -> bool {
        self.numer() == 1 && self.denom() <= 128 && self.denom().count_ones() == 1
    }

    /// True when a tuplet with this ratio keeps lengths on the time grid.
    pub(crate) fn divides_tuplet_grid(self) -> bool {
        TUPLET_GRID % self.denom() == 0
    }

    /// True when note values can add up to this. Check outside input before adding it.
    pub(crate) fn is_on_time_grid(self) -> bool {
        TIME_GRID % self.denom() == 0
    }
}

impl std::ops::Add for Fraction {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        Self(self.0 + rhs.0)
    }
}

impl std::ops::Sub for Fraction {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self::Output {
        Self(self.0 - rhs.0)
    }
}

impl std::ops::Mul for Fraction {
    type Output = Self;

    fn mul(self, rhs: Self) -> Self::Output {
        Self(self.0 * rhs.0)
    }
}

impl std::ops::Div for Fraction {
    type Output = Self;

    fn div(self, rhs: Self) -> Self::Output {
        Self(self.0 / rhs.0)
    }
}

impl std::fmt::Display for Fraction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.denom() == 1 {
            write!(f, "{}", self.numer())
        } else {
            write!(f, "{}/{}", self.numer(), self.denom())
        }
    }
}

impl Serialize for Fraction {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Fraction {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

impl JsonSchema for Fraction {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "Fraction".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "pattern": "^-?[0-9]+(/[0-9]+)?$",
            "description": "An exact fraction of a whole note, as text: 0, 1/8, 3/8, 1/12."
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error("{0:?} is not a fraction such as 3/8")]
pub struct ParseFractionError(pub String);

impl std::str::FromStr for Fraction {
    type Err = ParseFractionError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let error = || ParseFractionError(input.to_string());
        if let Some((numer, denom)) = input.split_once('/') {
            let numer: i64 = numer.parse().map_err(|_| error())?;
            let denom: i64 = denom.parse().map_err(|_| error())?;
            if denom <= 0 {
                return Err(error());
            }
            Ok(Self::new(numer, denom))
        } else {
            let numer: i64 = input.parse().map_err(|_| error())?;
            Ok(Self::new(numer, 1))
        }
    }
}

/// A note length: the written note value, augmentation dots and tuplets. An eighth-note
/// triplet member has base 1/8 and tuplet 3:2. A gap no note value writes has an arbitrary
/// base and neither dots nor tuplets.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Duration {
    pub base: Fraction,
    pub dots: u8,
    pub tuplets: Tuplets,
}

impl Duration {
    pub const MAX_DOTS: u8 = 3;

    /// An undotted length of `1 / denominator` of a whole note.
    pub fn plain(denominator: i64) -> Self {
        Self {
            base: Fraction::new(1, denominator),
            dots: 0,
            tuplets: Tuplets::NONE,
        }
    }

    /// The exact sounding length.
    pub fn length(self) -> Fraction {
        self.written() * self.tuplets.ratio()
    }

    /// The length as written, before tuplets: each dot adds half of the length before it.
    pub(crate) fn written(self) -> Fraction {
        assert!(self.dots <= Self::MAX_DOTS, "at most three dots");
        let halves = 1_i128 << self.dots;
        Fraction(self.base.0 * Ratio::new(2 * halves - 1, halves))
    }

    /// True for a note value (with any tuplets and dots), or a plain length on the time grid,
    /// which the editor writes to fill a gap between tuplets.
    pub(crate) fn is_writable(self) -> bool {
        let gap = self.dots == 0
            && self.tuplets.is_empty()
            && self.base > Fraction::ZERO
            && self.base.0 <= Ratio::from_integer(MAX_BASE)
            && self.base.is_on_time_grid();

        self.dots <= Self::MAX_DOTS && (self.base.is_note_value() || gap)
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
                dots: 1,
                ..Duration::plain(4)
            }
            .length(),
            Fraction::new(3, 8)
        );
        assert_eq!(
            Duration {
                dots: 2,
                ..Duration::plain(4)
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

    #[test]
    fn numerators_and_denominators_are_reduced() {
        assert_eq!(Fraction::new(3, 8).numer(), 3);
        assert_eq!(Fraction::new(3, 8).denom(), 8);
        assert_eq!(Fraction::new(6, 16).numer(), 3);
        assert_eq!(Fraction::new(6, 16).denom(), 8);
    }

    #[test]
    fn fractions_display_in_the_mcp_form() {
        assert_eq!(Fraction::ZERO.to_string(), "0");
        assert_eq!(Fraction::new(1, 1).to_string(), "1");
        assert_eq!(Fraction::new(3, 8).to_string(), "3/8");
        assert_eq!(Fraction::new(-1, 8).to_string(), "-1/8");
    }

    #[test]
    fn fractions_parse_whole_numbers_and_ratios() {
        use std::str::FromStr;

        assert_eq!(Fraction::from_str("3/8").unwrap(), Fraction::new(3, 8));
        assert_eq!(Fraction::from_str("6/16").unwrap(), Fraction::new(3, 8));
        assert_eq!(Fraction::from_str("2").unwrap(), Fraction::new(2, 1));
        assert_eq!(Fraction::from_str("-1/8").unwrap(), Fraction::new(-1, 8));
        assert_eq!(Fraction::from_str("0").unwrap(), Fraction::ZERO);
        for bad in ["1/0", "x", "1/"] {
            assert!(Fraction::from_str(bad).is_err(), "{bad}");
        }
        let error = Fraction::from_str("x").unwrap_err();
        assert_eq!(error, ParseFractionError("x".to_string()));
        assert_eq!(error.to_string(), "\"x\" is not a fraction such as 3/8");
    }

    #[test]
    fn note_values_are_plain_powers_of_two() {
        for denominator in [1, 2, 4, 8, 16, 32, 64, 128] {
            assert!(
                Fraction::new(1, denominator).is_note_value(),
                "1/{denominator}"
            );
        }
        for value in [
            Fraction::new(1, 12),
            Fraction::new(3, 8),
            Fraction::new(1, 256),
            Fraction::new(2, 1),
        ] {
            assert!(!value.is_note_value(), "{value}");
        }
    }

    #[test]
    fn multiply_and_divide_are_exact() {
        assert_eq!(
            Fraction::new(3, 8) * Fraction::new(2, 3),
            Fraction::new(1, 4)
        );
        assert_eq!(
            Fraction::new(1, 8) / Fraction::new(3, 2),
            Fraction::new(1, 12)
        );
    }

    #[test]
    fn fractions_serialize_as_text_and_round_trip() {
        for (fraction, text) in [
            (Fraction::ZERO, "0"),
            (Fraction::new(1, 1), "1"),
            (Fraction::new(3, 8), "3/8"),
            (Fraction::new(-1, 8), "-1/8"),
        ] {
            assert_eq!(serde_json::to_value(fraction).unwrap(), text);
            assert_eq!(
                serde_json::from_value::<Fraction>(serde_json::json!(text)).unwrap(),
                fraction
            );
        }
        let error = serde_json::from_value::<Fraction>(serde_json::json!("x")).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("\"x\" is not a fraction such as 3/8")
        );
    }

    #[test]
    fn fraction_schema_is_an_inline_pattern_string() {
        let schema = schemars::schema_for!(Fraction);
        let value = serde_json::to_value(&schema).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "$schema": "https://json-schema.org/draft/2020-12/schema",
                "title": "Fraction",
                "type": "string",
                "pattern": "^-?[0-9]+(/[0-9]+)?$",
                "description": "An exact fraction of a whole note, as text: 0, 1/8, 3/8, 1/12."
            })
        );
        assert!(<Fraction as JsonSchema>::inline_schema());
    }
}
