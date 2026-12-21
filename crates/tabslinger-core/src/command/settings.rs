//! The commands for song, bar and track settings.

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize};

use crate::position::one;
use crate::{Key, MixChange, TimeSignature, Tuning};

/// Set the given texts of the song; the others stay.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SetSongInfo {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artist: Option<String>,
}

/// Set the tempo from bar `bar` up to the next tempo change.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SetTempo {
    /// Bar number, from 1. Default 1.
    #[serde(default = "one")]
    pub bar: u32,
    /// Quarter notes per minute.
    #[schemars(range(min = 20, max = 400))]
    pub bpm: u16,
}

/// Set the key from bar `bar` up to the next key change.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SetKey {
    /// Bar number, from 1. Default 1.
    #[serde(default = "one")]
    pub bar: u32,
    pub key: Key,
}

/// Set the time signature from bar `bar` up to the next change. Beats never move.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SetTimeSignature {
    /// Bar number, from 1. Default 1.
    #[serde(default = "one")]
    pub bar: u32,
    pub sig: TimeSignature,
}

/// Start a section at bar `bar`, or remove it with `name` null.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SetSection {
    /// Bar number, from 1.
    pub bar: u32,
    /// The section name, or null to remove the section.
    #[serde(deserialize_with = "name_or_null")]
    #[schemars(schema_with = "name_schema")]
    pub name: Option<String>,
}

/// Reads `name` so that leaving it out is an error, not a removal.
fn name_or_null<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    Option::deserialize(deserializer)
}

fn name_schema(_: &mut SchemaGenerator) -> Schema {
    json_schema!({
        "type": ["string", "null"],
        "description": "The section name, or null to remove the section."
    })
}

/// What a tuning or capo change keeps.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum KeepOnRetune {
    /// Notes keep their string and fret and sound different.
    #[default]
    Frets,
    /// Notes keep their sounding pitch and get new frets or strings.
    Pitches,
}

/// Change the given settings of a track; the others stay.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SetTrack {
    /// Track number, from 1. Default 1.
    #[serde(default = "one")]
    pub track: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The sound for later playback.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instrument: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tuning: Option<Tuning>,
    /// Capo fret, 0 for none. Frets count from the capo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(max = 12))]
    pub capo: Option<u8>,
    /// What a tuning or capo change keeps. Default "frets".
    #[serde(default)]
    pub keep: KeepOnRetune,
    #[serde(flatten)]
    pub mix: MixChange,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_section_needs_a_name_or_an_explicit_null() {
        let parse = serde_json::from_str::<SetSection>;
        assert_eq!(parse(r#"{"bar":2,"name":null}"#).unwrap().name, None);
        assert!(parse(r#"{"bar":2}"#).is_err());
        let schema = serde_json::to_value(schemars::schema_for!(SetSection)).unwrap();
        assert_eq!(schema["required"], serde_json::json!(["bar", "name"]));
    }
}
