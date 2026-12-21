//! The commands that add, remove and reorder tracks, and turn voices on or off.

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};

use crate::Tuning;

/// Add a track with the song's bars, empty.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AddTrack {
    pub name: String,
    /// The sound for later playback.
    #[serde(default)]
    pub instrument: String,
    /// A preset id or pitches by string. Default standard.
    #[serde(default = "standard")]
    #[schemars(schema_with = "tuning_schema")]
    pub tuning: Tuning,
    /// Capo fret, 0 for none. Default 0.
    #[serde(default)]
    #[schemars(range(max = 12))]
    pub capo: u8,
    /// The number the new track gets. Default: after the last track.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<u32>,
}

fn standard() -> Tuning {
    Tuning::STANDARD
}

fn tuning_schema(generator: &mut SchemaGenerator) -> Schema {
    let tuning = generator.subschema_for::<Tuning>();
    json_schema!({ "allOf": [tuning], "description": "A preset id or pitches by string. Default standard." })
}

/// Remove a track and its notes. A song keeps at least one.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DeleteTrack {
    /// Track number, from 1.
    pub track: u32,
}

/// Add a copy of a track with its notes, named "name copy", after it.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DuplicateTrack {
    /// Track number, from 1.
    pub track: u32,
}

/// Give track `track` the number `to`; the tracks between move up or down.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MoveTrack {
    /// Track number, from 1.
    pub track: u32,
    /// Its new number.
    pub to: u32,
}

/// Turn voices 2 to 4 on or off for the whole song.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SetVoicesEnabled {
    pub enabled: bool,
}
