//! Score marks: dynamics, texts, and the repeat signs of master bars.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::bounded::bounded_u8;

bounded_u8!(
    /// How often a repeated passage is played.
    PlayCount,
    2,
    16
);

/// Loudness, from ppp to fff.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Dynamic {
    Ppp,
    Pp,
    P,
    Mp,
    Mf,
    F,
    Ff,
    Fff,
}

/// A wedge over beats; neighbouring beats with the same value draw as one.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Hairpin {
    Crescendo,
    Diminuendo,
}

/// A chord name or a free text above a beat: trimmed, 1 to 64 characters.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct MarkText(String);

impl MarkText {
    pub const MAX_CHARS: usize = 64;

    pub fn new(text: &str) -> Option<Self> {
        let text = text.trim();
        (1..=Self::MAX_CHARS)
            .contains(&text.chars().count())
            .then(|| Self(text.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Serialize for MarkText {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for MarkText {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::new(&text).ok_or_else(|| serde::de::Error::custom("a text has 1 to 64 characters"))
    }
}

impl JsonSchema for MarkText {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "MarkText".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({"type": "string", "minLength": 1, "maxLength": Self::MAX_CHARS})
    }
}

/// The ending numbers over a bar, each 1 to 8; none for a bar outside an ending.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub struct Endings(u8);

impl Endings {
    const MAX: u8 = 8;

    /// None when a number is not 1 to 8.
    pub fn new(numbers: impl IntoIterator<Item = u8>) -> Option<Self> {
        numbers
            .into_iter()
            .try_fold(Self::default(), |set, number| {
                (1..=Self::MAX)
                    .contains(&number)
                    .then(|| Self(set.0 | 1 << (number - 1)))
            })
    }

    /// Ascending.
    pub fn numbers(self) -> impl Iterator<Item = u8> {
        (1..=Self::MAX).filter(move |number| self.0 & (1 << (number - 1)) != 0)
    }

    pub fn is_empty(&self) -> bool {
        self.0 == 0
    }
}

impl Serialize for Endings {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.numbers())
    }
}

impl<'de> Deserialize<'de> for Endings {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let numbers = Vec::<u8>::deserialize(deserializer)?;
        Self::new(numbers).ok_or_else(|| serde::de::Error::custom("ending numbers are 1 to 8"))
    }
}

impl JsonSchema for Endings {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "Endings".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "array",
            "items": {"type": "integer", "minimum": 1, "maximum": Self::MAX}
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_are_trimmed_and_bounded() {
        assert_eq!(MarkText::new("  Am7 ").unwrap().as_str(), "Am7");
        assert_eq!(MarkText::new("   "), None);
        assert!(MarkText::new(&"é".repeat(64)).is_some());
        assert_eq!(MarkText::new(&"x".repeat(65)), None);
    }

    #[test]
    fn ending_numbers_are_a_set_of_1_to_8() {
        let endings = Endings::new([3, 1, 3]).unwrap();
        assert_eq!(endings.numbers().collect::<Vec<_>>(), [1, 3]);
        assert_eq!(Endings::new([0]), None);
        assert_eq!(Endings::new([9]), None);
        assert!(Endings::new([]).unwrap().is_empty());
    }
}
