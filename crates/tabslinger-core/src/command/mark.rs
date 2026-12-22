//! The commands for score marks on beats and for repeats and endings.

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize};

use crate::position::one;
use crate::{
    BarreFret, BeatPosition, Dynamic, Endings, Hairpin, MarkText, Ottava, PlayCount, RangeEnd,
    TrackSound,
};

/// One score mark and its value.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Mark {
    Dynamic {
        level: Dynamic,
    },
    Hairpin {
        direction: Hairpin,
    },
    Fermata,
    ChordName {
        name: MarkText,
    },
    Text {
        text: MarkText,
    },
    /// A barre on a fret, drawn "C VII", or "½C VII" when half. It holds for every voice.
    Barre {
        fret: BarreFret,
        #[serde(default)]
        half: bool,
    },
    /// The staff is written away from the sounding octave: 8va, 8vb, 15ma or 15mb. The tab
    /// and the sound stay. It holds for every voice.
    Octave {
        shift: Ottava,
    },
    /// The track's amp from this beat on, "clean" or "distorted", until the next such mark.
    /// It holds for every voice.
    Sound {
        sound: TrackSound,
    },
}

/// A mark without its value, as clear_mark names it.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MarkKind {
    Dynamic,
    Hairpin,
    Fermata,
    ChordName,
    Text,
    Barre,
    Octave,
    Sound,
}

impl Mark {
    pub fn kind(&self) -> MarkKind {
        match self {
            Mark::Dynamic { .. } => MarkKind::Dynamic,
            Mark::Hairpin { .. } => MarkKind::Hairpin,
            Mark::Fermata => MarkKind::Fermata,
            Mark::ChordName { .. } => MarkKind::ChordName,
            Mark::Text { .. } => MarkKind::Text,
            Mark::Barre { .. } => MarkKind::Barre,
            Mark::Octave { .. } => MarkKind::Octave,
            Mark::Sound { .. } => MarkKind::Sound,
        }
    }
}

/// Put a mark on the beat at `pos`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SetMark {
    #[serde(flatten)]
    pub at: BeatPosition,
    /// Every beat up to this one; only for a hairpin, barre, octave or sound.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<RangeEnd>,
    pub mark: Mark,
}

/// Remove a mark from the beat at `pos`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ClearMark {
    #[serde(flatten)]
    pub at: BeatPosition,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<RangeEnd>,
    #[serde(rename = "type")]
    pub kind: MarkKind,
}

/// Set or clear the repeat signs of a bar; what is left out stays.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SetRepeat {
    /// Bar number, from 1.
    pub bar: u32,
    /// A repeat sign at the start of the bar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<bool>,
    /// A repeat sign at the end of the bar; false or null removes it.
    #[serde(
        default,
        deserialize_with = "given",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(schema_with = "end_schema")]
    pub end: Option<Option<bool>>,
    /// How often the passage is played; sets the end sign. Default 2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<PlayCount>,
}

/// Reads a field that is there, null or not.
fn given<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Option<bool>>, D::Error> {
    Option::deserialize(deserializer).map(Some)
}

fn end_schema(_: &mut SchemaGenerator) -> Schema {
    json_schema!({
        "type": ["boolean", "null"],
        "description": "A repeat sign at the end of the bar; false or null removes it."
    })
}

/// Put ending numbers over bars `bar ..= last_bar`; no numbers removes them.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SetEnding {
    /// Bar number, from 1. Default 1.
    #[serde(default = "one")]
    pub bar: u32,
    /// Default: `bar`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_bar: Option<u32>,
    /// Each 1 to 8, such as [1, 2].
    pub numbers: Endings,
}
