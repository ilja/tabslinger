//! The written meter of a bar.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::Fraction;

/// A time signature as written. 4/4 and 2/2 last equally long but stay distinct.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub const COMMON: Self = Self {
        numerator: 4,
        denominator: 4,
    };

    /// The largest numerator and denominator a file may hold.
    const MAX_TERM: u8 = 64;

    /// None unless the numerator is 1 to 64 and the denominator a power of two up to 64.
    pub fn new(numerator: u8, denominator: u8) -> Option<Self> {
        let valid = (1..=Self::MAX_TERM).contains(&numerator)
            && denominator <= Self::MAX_TERM
            && denominator.is_power_of_two();
        valid.then_some(Self {
            numerator,
            denominator,
        })
    }

    /// The length of a full bar.
    pub fn length(self) -> Fraction {
        Fraction::new(self.numerator.into(), self.denominator.into())
    }
}

impl Serialize for TimeSignature {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&format!("{}/{}", self.numerator, self.denominator))
    }
}

impl<'de> Deserialize<'de> for TimeSignature {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let error =
            || serde::de::Error::custom(format!("{text:?} is not a time signature such as 4/4"));
        let (numerator, denominator) = text.split_once('/').ok_or_else(error)?;
        let numerator: u8 = numerator.parse().map_err(|_| error())?;
        let denominator: u8 = denominator.parse().map_err(|_| error())?;
        Self::new(numerator, denominator).ok_or_else(error)
    }
}

impl JsonSchema for TimeSignature {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "TimeSignature".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "pattern": "^[0-9]+/[0-9]+$",
            "description": "A written time signature, e.g. 4/4."
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_time_lasts_a_whole_note() {
        assert_eq!(TimeSignature::COMMON.length(), Fraction::new(1, 1));
    }

    #[test]
    fn written_meter_stays_distinct() {
        let cut_time = TimeSignature {
            numerator: 2,
            denominator: 2,
        };
        assert_ne!(TimeSignature::COMMON, cut_time);
        assert_eq!(TimeSignature::COMMON.length(), cut_time.length());
    }

    #[test]
    fn seven_eight_lasts_seven_eighths() {
        let meter = TimeSignature {
            numerator: 7,
            denominator: 8,
        };
        assert_eq!(meter.length(), Fraction::new(7, 8));
    }

    #[test]
    fn time_signatures_serialize_as_text_and_parse_strictly() {
        assert_eq!(serde_json::to_value(TimeSignature::COMMON).unwrap(), "4/4");
        assert_eq!(
            serde_json::from_value::<TimeSignature>(serde_json::json!("4/4")).unwrap(),
            TimeSignature::COMMON
        );
        let seven_eight: TimeSignature = serde_json::from_value(serde_json::json!("7/8")).unwrap();
        assert_eq!(seven_eight.numerator, 7);
        assert_eq!(seven_eight.denominator, 8);
        for bad in ["4/0", "0/4", "4", "4/4/4", "x/y", ""] {
            assert!(
                serde_json::from_value::<TimeSignature>(serde_json::json!(bad)).is_err(),
                "{bad}"
            );
        }
        assert!(serde_json::from_value::<TimeSignature>(serde_json::json!(44)).is_err());
    }

    #[test]
    fn time_signature_schema_is_an_inline_pattern_string() {
        let schema = schemars::schema_for!(TimeSignature);
        let value = serde_json::to_value(&schema).unwrap();
        assert_eq!(value["type"], "string");
        assert_eq!(value["pattern"], "^[0-9]+/[0-9]+$");
        assert!(<TimeSignature as JsonSchema>::inline_schema());
    }
}
