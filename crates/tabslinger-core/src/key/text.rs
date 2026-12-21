//! Keys as text: "E minor", "Bb major", "F# minor".

use std::borrow::Cow;
use std::str::FromStr;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::{Key, Mode};

/// A text that names no key with at most seven sharps or flats.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error("{0:?} is not a key such as \"E minor\", \"Bb major\" or \"F# minor\".")]
pub struct ParseKeyError(String);

impl FromStr for Key {
    type Err = ParseKeyError;

    fn from_str(text: &str) -> Result<Self, ParseKeyError> {
        let wanted = text.trim().replace('♭', "b").replace('♯', "#");
        (-7..=7)
            .flat_map(|fifths| [Mode::Major, Mode::Minor].map(|mode| Key { fifths, mode }))
            .find(|key| key.ascii_label().eq_ignore_ascii_case(&wanted))
            .ok_or_else(|| ParseKeyError(text.to_string()))
    }
}

impl Key {
    /// The label with "b" and "#" for flat and sharp.
    fn ascii_label(self) -> String {
        self.label().replace('♭', "b").replace('♯', "#")
    }
}

impl Serialize for Key {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.ascii_label())
    }
}

impl<'de> Deserialize<'de> for Key {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

impl JsonSchema for Key {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "Key".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "description": "A key such as \"E minor\", \"Bb major\" or \"F# minor\"."
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_parses_back_from_its_label_in_either_spelling() {
        for fifths in -7..=7 {
            for mode in [Mode::Major, Mode::Minor] {
                let key = Key::new(fifths, mode).unwrap();
                assert_eq!(key.label().parse(), Ok(key));
                assert_eq!(key.ascii_label().parse(), Ok(key));
            }
        }
        assert_eq!("bb MAJOR".parse(), Ok(Key::new(-2, Mode::Major).unwrap()));
        for bad in ["H minor", "E", "Fb minor", ""] {
            assert!(bad.parse::<Key>().is_err(), "{bad}");
        }
    }
}
