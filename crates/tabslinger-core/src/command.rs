//! One struct per MCP editing tool.

use crate::{BeatPosition, NotePosition, NoteValue};

/// One MCP tool call; also a batch step.
#[derive(Clone, Debug, Eq, PartialEq)]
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
        }
    }
}

/// Write a beat at `at`; empty `notes` is a rest.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WriteBeat {
    pub at: BeatPosition,
    pub value: NoteValue,
    pub notes: Vec<crate::NoteInput>,
}

/// Put `fret` on the string of an existing beat (a rest becomes a note).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SetNote {
    pub at: NotePosition,
    pub fret: u8,
}

/// Remove the note; the last note leaves a rest of the same length.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeleteNote {
    pub at: NotePosition,
}

/// Give the beat at `at` a new length, keeping its notes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SetDuration {
    pub at: BeatPosition,
    pub value: NoteValue,
}

/// Turn the beat at `at` into a rest of the same length. Later beats never move.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeleteBeat {
    pub at: BeatPosition,
}

/// Tie the note at `at` from the previous note on its string, or untie it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SetTie {
    pub at: NotePosition,
    pub tied: bool,
}

/// Insert `count` empty bars before bar `bar` on every track; `bar` = bar count + 1 appends.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InsertBars {
    pub bar: u32,
    pub count: u32,
}

/// Delete bars `bar .. bar + count` on every track.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeleteBars {
    pub bar: u32,
    pub count: u32,
}

/// Empty voice `voice` of track `track` in bars `first_bar ..= last_bar`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClearRange {
    pub track: u32,
    pub voice: u32,
    pub first_bar: u32,
    pub last_bar: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Fraction, NoteInput as Input};

    #[test]
    fn command_tool_names_match_mcp() {
        let beat = BeatPosition {
            track: 1,
            bar: 1,
            voice: 1,
            pos: Fraction::ZERO,
        };
        let note = NotePosition { beat, string: 1 };
        let value = NoteValue::plain(4);
        let cases = [
            (
                Command::WriteBeat(WriteBeat {
                    at: beat,
                    value,
                    notes: vec![Input { string: 1, fret: 0 }],
                }),
                "write_beat",
            ),
            (Command::SetNote(SetNote { at: note, fret: 1 }), "set_note"),
            (Command::DeleteNote(DeleteNote { at: note }), "delete_note"),
            (
                Command::SetDuration(SetDuration { at: beat, value }),
                "set_duration",
            ),
            (Command::DeleteBeat(DeleteBeat { at: beat }), "delete_beat"),
            (
                Command::SetTie(SetTie {
                    at: note,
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
        ];
        for (command, name) in cases {
            assert_eq!(command.tool(), name);
        }
    }
}
