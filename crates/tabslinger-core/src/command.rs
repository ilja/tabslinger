//! One struct per MCP editing tool.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

mod course;
mod mark;
mod settings;
mod technique;
mod time;
mod tracks;

pub use course::{ClearSign, SetSign, SetSwing};
pub use mark::{ClearMark, Mark, MarkKind, SetEnding, SetMark, SetRepeat};
pub use settings::{
    KeepOnRetune, SetKey, SetSection, SetSongInfo, SetTempo, SetTimeSignature, SetTrack,
};
pub use technique::{ClearTechnique, RangeEnd, SetTechnique, Technique, TechniqueKind};
pub use time::{DeleteTime, InsertTime, MakeTuplet, RemoveTuplet};
pub use tracks::{AddTrack, DeleteTrack, DuplicateTrack, MoveTrack, SetVoicesEnabled};

use crate::position::one;
use crate::{BeatPosition, Fret, NoteInput, NotePosition, NoteValue};

/// One MCP tool call; also a batch step.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "tool", rename_all = "snake_case")]
pub enum Command {
    WriteBeat(WriteBeat),
    SetNote(SetNote),
    DeleteNote(DeleteNote),
    SetDuration(SetDuration),
    DeleteBeat(DeleteBeat),
    SetTie(SetTie),
    InsertBars(InsertBars),
    DeleteBars(DeleteBars),
    ClearRange(ClearRange),
    SetSongInfo(SetSongInfo),
    SetTempo(SetTempo),
    SetKey(SetKey),
    SetTimeSignature(SetTimeSignature),
    SetSection(SetSection),
    SetTrack(SetTrack),
    MakeTuplet(MakeTuplet),
    RemoveTuplet(RemoveTuplet),
    InsertTime(InsertTime),
    DeleteTime(DeleteTime),
    SetTechnique(SetTechnique),
    ClearTechnique(ClearTechnique),
    SetMark(SetMark),
    ClearMark(ClearMark),
    SetRepeat(SetRepeat),
    SetEnding(SetEnding),
    SetSwing(SetSwing),
    SetSign(SetSign),
    ClearSign(ClearSign),
    AddTrack(AddTrack),
    DeleteTrack(DeleteTrack),
    DuplicateTrack(DuplicateTrack),
    MoveTrack(MoveTrack),
    SetVoicesEnabled(SetVoicesEnabled),
}

impl Command {
    /// The MCP tool name: "write_beat", "set_note", ... "clear_range".
    pub fn tool(&self) -> &'static str {
        match self {
            Command::WriteBeat(_) => "write_beat",
            Command::SetNote(_) => "set_note",
            Command::DeleteNote(_) => "delete_note",
            Command::SetDuration(_) => "set_duration",
            Command::DeleteBeat(_) => "delete_beat",
            Command::SetTie(_) => "set_tie",
            Command::InsertBars(_) => "insert_bars",
            Command::DeleteBars(_) => "delete_bars",
            Command::ClearRange(_) => "clear_range",
            Command::SetSongInfo(_) => "set_song_info",
            Command::SetTempo(_) => "set_tempo",
            Command::SetKey(_) => "set_key",
            Command::SetTimeSignature(_) => "set_time_signature",
            Command::SetSection(_) => "set_section",
            Command::SetTrack(_) => "set_track",
            Command::MakeTuplet(_) => "make_tuplet",
            Command::RemoveTuplet(_) => "remove_tuplet",
            Command::InsertTime(_) => "insert_time",
            Command::DeleteTime(_) => "delete_time",
            Command::SetTechnique(_) => "set_technique",
            Command::ClearTechnique(_) => "clear_technique",
            Command::SetMark(_) => "set_mark",
            Command::ClearMark(_) => "clear_mark",
            Command::SetRepeat(_) => "set_repeat",
            Command::SetEnding(_) => "set_ending",
            Command::SetSwing(_) => "set_swing",
            Command::SetSign(_) => "set_sign",
            Command::ClearSign(_) => "clear_sign",
            Command::AddTrack(_) => "add_track",
            Command::DeleteTrack(_) => "delete_track",
            Command::DuplicateTrack(_) => "duplicate_track",
            Command::MoveTrack(_) => "move_track",
            Command::SetVoicesEnabled(_) => "set_voices_enabled",
        }
    }
}

/// Write a beat at `at`; empty `notes` is a rest.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct WriteBeat {
    #[serde(flatten)]
    pub at: BeatPosition,
    #[serde(flatten)]
    pub value: NoteValue,
    /// Notes of the beat; empty or missing writes a rest.
    #[serde(default)]
    pub notes: Vec<NoteInput>,
}

/// Put `fret` on the string of an existing beat (a rest becomes a note).
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SetNote {
    #[serde(flatten)]
    pub at: NotePosition,
    /// 0 to 24, or "x" for a muted string.
    pub fret: Fret,
}

/// Remove the note; the last note leaves a rest of the same length.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DeleteNote {
    #[serde(flatten)]
    pub at: NotePosition,
}

/// Give the beat at `at` a new length, keeping its notes.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SetDuration {
    #[serde(flatten)]
    pub at: BeatPosition,
    #[serde(flatten)]
    pub value: NoteValue,
}

/// Turn the beat at `at` into a rest of the same length. Later beats never move.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DeleteBeat {
    #[serde(flatten)]
    pub at: BeatPosition,
}

/// Tie the note at `at` from the previous note on its string, or untie it.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SetTie {
    #[serde(flatten)]
    pub at: NotePosition,
    /// True ties the note from the previous note on its string.
    pub tied: bool,
}

/// Insert `count` empty bars before bar `bar` on every track; `bar` = bar count + 1 appends.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct InsertBars {
    pub bar: u32,
    pub count: u32,
}

/// Delete bars `bar .. bar + count` on every track.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DeleteBars {
    pub bar: u32,
    pub count: u32,
}

/// Empty voice `voice` of track `track` in bars `first_bar ..= last_bar`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ClearRange {
    #[serde(default = "one")]
    pub track: u32,
    #[serde(default = "one")]
    pub voice: u32,
    pub first_bar: u32,
    pub last_bar: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Fraction, NoteInput as Input};

    fn beat() -> BeatPosition {
        BeatPosition {
            track: 1,
            bar: 1,
            voice: 1,
            pos: Fraction::ZERO,
        }
    }

    fn note() -> NotePosition {
        NotePosition {
            beat: beat(),
            string: 1,
        }
    }

    fn cases() -> Vec<(Command, &'static str)> {
        vec![
            (
                Command::WriteBeat(WriteBeat {
                    at: beat(),
                    value: NoteValue::plain(4),
                    notes: vec![Input {
                        string: 1,
                        fret: Fret::Number(0),
                    }],
                }),
                "write_beat",
            ),
            (
                Command::SetNote(SetNote {
                    at: note(),
                    fret: Fret::Number(1),
                }),
                "set_note",
            ),
            (
                Command::DeleteNote(DeleteNote { at: note() }),
                "delete_note",
            ),
            (
                Command::SetDuration(SetDuration {
                    at: beat(),
                    value: NoteValue::plain(4),
                }),
                "set_duration",
            ),
            (
                Command::DeleteBeat(DeleteBeat { at: beat() }),
                "delete_beat",
            ),
            (
                Command::SetTie(SetTie {
                    at: note(),
                    tied: true,
                }),
                "set_tie",
            ),
            (
                Command::InsertBars(InsertBars { bar: 1, count: 1 }),
                "insert_bars",
            ),
            (
                Command::DeleteBars(DeleteBars { bar: 1, count: 1 }),
                "delete_bars",
            ),
            (
                Command::ClearRange(ClearRange {
                    track: 1,
                    voice: 1,
                    first_bar: 1,
                    last_bar: 1,
                }),
                "clear_range",
            ),
            (
                Command::SetSongInfo(SetSongInfo {
                    title: Some("T".into()),
                    ..SetSongInfo::default()
                }),
                "set_song_info",
            ),
            (Command::SetTempo(SetTempo { bar: 1, bpm: 96 }), "set_tempo"),
            (
                Command::SetKey(SetKey {
                    bar: 1,
                    key: crate::Key::E_MINOR,
                }),
                "set_key",
            ),
            (
                Command::SetTimeSignature(SetTimeSignature {
                    bar: 1,
                    sig: crate::TimeSignature::COMMON,
                }),
                "set_time_signature",
            ),
            (
                Command::SetSection(SetSection { bar: 1, name: None }),
                "set_section",
            ),
            (
                Command::SetTrack(SetTrack {
                    track: 1,
                    name: None,
                    instrument: None,
                    tuning: Some(crate::Tuning::STANDARD),
                    capo: Some(2),
                    keep: KeepOnRetune::Pitches,
                    mix: crate::MixChange {
                        sound: Some(crate::TrackSound::Distorted),
                        volume: crate::Volume::new(60),
                        ..Default::default()
                    },
                }),
                "set_track",
            ),
            (
                Command::MakeTuplet(MakeTuplet {
                    at: beat(),
                    to_pos: Fraction::new(1, 4),
                    tuplet: crate::Tuplet::TRIPLET,
                }),
                "make_tuplet",
            ),
            (
                Command::RemoveTuplet(RemoveTuplet { at: beat() }),
                "remove_tuplet",
            ),
            (
                Command::InsertTime(InsertTime {
                    at: beat(),
                    length: Fraction::new(1, 4),
                }),
                "insert_time",
            ),
            (
                Command::DeleteTime(DeleteTime {
                    at: beat(),
                    length: Fraction::new(1, 4),
                }),
                "delete_time",
            ),
            (
                Command::SetTechnique(SetTechnique {
                    at: beat(),
                    string: Some(1),
                    to: None,
                    technique: Technique::Harmonic(crate::Harmonic::Natural),
                }),
                "set_technique",
            ),
            (
                Command::ClearTechnique(ClearTechnique {
                    at: beat(),
                    string: None,
                    to: Some(RangeEnd {
                        bar: 2,
                        pos: Fraction::ZERO,
                    }),
                    kind: TechniqueKind::PalmMute,
                }),
                "clear_technique",
            ),
            (
                Command::SetMark(SetMark {
                    at: beat(),
                    to: None,
                    mark: Mark::Fermata,
                }),
                "set_mark",
            ),
            (
                Command::ClearMark(ClearMark {
                    at: beat(),
                    to: None,
                    kind: MarkKind::Text,
                }),
                "clear_mark",
            ),
            (
                Command::SetRepeat(SetRepeat {
                    bar: 1,
                    start: Some(true),
                    end: Some(None),
                    count: None,
                }),
                "set_repeat",
            ),
            (
                Command::SetEnding(SetEnding {
                    bar: 1,
                    last_bar: None,
                    numbers: crate::Endings::default(),
                }),
                "set_ending",
            ),
            (
                Command::AddTrack(AddTrack {
                    name: "Bass".into(),
                    instrument: String::new(),
                    tuning: crate::Tuning::STANDARD,
                    capo: 0,
                    at: Some(1),
                }),
                "add_track",
            ),
            (
                Command::DeleteTrack(DeleteTrack { track: 2 }),
                "delete_track",
            ),
            (
                Command::DuplicateTrack(DuplicateTrack { track: 1 }),
                "duplicate_track",
            ),
            (
                Command::MoveTrack(MoveTrack { track: 1, to: 2 }),
                "move_track",
            ),
            (
                Command::SetVoicesEnabled(SetVoicesEnabled { enabled: true }),
                "set_voices_enabled",
            ),
        ]
    }

    #[test]
    fn command_tool_names_match_mcp() {
        for (command, name) in cases() {
            assert_eq!(command.tool(), name);
        }
    }

    #[test]
    fn commands_round_trip_as_tagged_json() {
        for (command, name) in cases() {
            let value = serde_json::to_value(&command).unwrap();
            assert_eq!(value["tool"], name);
            let back: Command = serde_json::from_value(value).unwrap();
            assert_eq!(back, command);
        }
    }

    #[test]
    fn write_beat_deserializes_the_design_example_and_fills_defaults() {
        let command: Command = serde_json::from_str(
            r#"{"tool":"write_beat","bar":2,"pos":"1/2","length":"1/8","tuplet":"3:2","notes":[{"string":3,"fret":7}]}"#,
        )
        .unwrap();
        assert_eq!(
            command,
            Command::WriteBeat(WriteBeat {
                at: BeatPosition {
                    track: 1,
                    bar: 2,
                    voice: 1,
                    pos: Fraction::new(1, 2),
                },
                value: NoteValue {
                    length: Fraction::new(1, 8),
                    dots: 0,
                    tuplet: crate::Tuplet::TRIPLET.into(),
                },
                notes: vec![Input {
                    string: 3,
                    fret: Fret::Number(7)
                }],
            })
        );
        assert_eq!(
            serde_json::to_value(&command).unwrap(),
            serde_json::json!({
                "tool": "write_beat",
                "track": 1,
                "bar": 2,
                "voice": 1,
                "pos": "1/2",
                "length": "1/8",
                "dots": 0,
                "tuplet": "3:2",
                "notes": [{"string": 3, "fret": 7}]
            })
        );
        let rest: Command =
            serde_json::from_str(r#"{"tool":"write_beat","bar":1,"pos":"0","length":"1/4"}"#)
                .unwrap();
        assert!(matches!(
            rest,
            Command::WriteBeat(WriteBeat { ref notes, .. }) if notes.is_empty()
        ));
    }

    #[test]
    fn bad_fraction_in_a_command_reports_the_fraction_error() {
        let error = serde_json::from_str::<Command>(
            r#"{"tool":"set_note","bar":2,"pos":"x","string":2,"fret":7}"#,
        )
        .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("\"x\" is not a fraction such as 3/8"),
            "{error}"
        );
    }

    #[test]
    fn clear_range_defaults_track_and_voice_to_one() {
        let command: Command =
            serde_json::from_str(r#"{"tool":"clear_range","first_bar":1,"last_bar":2}"#).unwrap();
        assert_eq!(
            command,
            Command::ClearRange(ClearRange {
                track: 1,
                voice: 1,
                first_bar: 1,
                last_bar: 2,
            })
        );
    }

    #[test]
    fn command_schema_is_a_tagged_one_of_without_root_object_type() {
        let schema = schemars::schema_for!(Command);
        let value = serde_json::to_value(&schema).unwrap();
        assert!(value.get("type").is_none());
        let variants = value["oneOf"].as_array().expect("oneOf variants");
        assert!(!variants.is_empty());
        for variant in variants {
            assert_eq!(variant["properties"]["tool"]["type"], "string");
        }
        let write_beat = &value["$defs"]["WriteBeat"];
        assert_eq!(write_beat["type"], "object");
        assert_eq!(
            write_beat["required"],
            serde_json::json!(["bar", "pos", "length"])
        );
        assert_eq!(write_beat["properties"]["track"]["default"], 1);
        assert_eq!(write_beat["properties"]["voice"]["default"], 1);
        assert_eq!(write_beat["properties"]["dots"]["maximum"], 3);
        assert_eq!(
            write_beat["properties"]["notes"]["items"]["$ref"],
            "#/$defs/NoteInput"
        );
        assert_eq!(
            value["$defs"]["NoteInput"]["properties"]["fret"]["oneOf"][0]["maximum"],
            24
        );
        assert_eq!(
            value["$defs"]["NoteInput"]["properties"]["string"]["minimum"],
            1
        );
        assert_eq!(
            value["$defs"]["NoteInput"]["properties"]["string"]["maximum"],
            6
        );
        assert_eq!(
            value["$defs"]["SetNote"]["properties"]["fret"]["oneOf"][0]["maximum"],
            24
        );
        assert_eq!(
            value["$defs"]["ClearRange"]["properties"]["track"]["default"],
            1
        );
        assert_eq!(
            value["$defs"]["ClearRange"]["properties"]["voice"]["default"],
            1
        );
    }
}
