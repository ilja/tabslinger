//! JSON envelopes, codes, messages and hints for tool results.

use serde_json::{Map, Value, json};
use tabslinger_core::{
    Command, CommandError, NotePosition, OpenDocument, Outcome, Song, Touched, outline,
    touched_bars,
};

use crate::call_tool::{Effect, ToolReply};

pub(crate) const INVALID_ARGUMENTS_HINT: &str = "Check the tool's input schema.";
const WRONG_DOCUMENT_HINT: &str = "Call get_outline.";
const CONFLICT_HINT: &str = "The later step stays; leave this edit or change it with a new edit.";

pub(crate) fn ok_map(open: &OpenDocument) -> Map<String, Value> {
    let mut map = Map::new();
    map.insert("ok".into(), Value::Bool(true));
    map.insert("document".into(), json!(open.id().to_string()));
    map.insert("revision".into(), json!(open.document().revision()));
    map
}

pub(crate) fn error_map(
    open: &OpenDocument,
    code: &str,
    message: &str,
    hint: Option<&str>,
) -> Map<String, Value> {
    let mut map = Map::new();
    map.insert("ok".into(), Value::Bool(false));
    map.insert("document".into(), json!(open.id().to_string()));
    map.insert("revision".into(), json!(open.document().revision()));
    map.insert("code".into(), json!(code));
    map.insert("message".into(), json!(message));
    if let Some(hint) = hint {
        map.insert("hint".into(), json!(hint));
    }
    map
}

pub(crate) fn reply(is_error: bool, map: Map<String, Value>, effect: Effect) -> ToolReply {
    ToolReply {
        is_error,
        result: Value::Object(map),
        effect,
    }
}

pub(crate) fn error_reply(
    open: &OpenDocument,
    code: &str,
    message: &str,
    hint: Option<&str>,
) -> ToolReply {
    reply(true, error_map(open, code, message, hint), Effect::None)
}

pub(crate) fn invalid_arguments(open: &OpenDocument, message: &str) -> ToolReply {
    error_reply(
        open,
        "invalid_arguments",
        message,
        Some(INVALID_ARGUMENTS_HINT),
    )
}

pub(crate) fn unknown_tool(open: &OpenDocument, name: &str) -> ToolReply {
    error_reply(
        open,
        "unknown_tool",
        &format!("There is no tool {name}."),
        None,
    )
}

pub(crate) fn agent_edits_disabled(open: &OpenDocument) -> ToolReply {
    error_reply(
        open,
        "agent_edits_disabled",
        "The user has turned off agent edits; only read tools work.",
        None,
    )
}

pub(crate) fn wrong_document(open: &OpenDocument, given: &str) -> ToolReply {
    error_reply(
        open,
        "wrong_document",
        &format!(
            "Document {given} is not open; the open document is {}.",
            open.id()
        ),
        Some(WRONG_DOCUMENT_HINT),
    )
}

pub(crate) fn stale_revision(open: &OpenDocument, expected: u64) -> ToolReply {
    let revision = open.document().revision();
    let message = format!(
        "The document changed since revision {expected}; it is at revision {revision}. Nothing was applied."
    );
    let hint = format!("Read the changed bars, then retry with expected_revision {revision}.");
    let changed = touched_json(
        &open.document().changed_since(expected),
        open.document().song(),
    );
    let mut map = error_map(open, "stale_revision", &message, Some(&hint));
    map.insert("changed".into(), changed);
    reply(true, map, Effect::None)
}

pub(crate) fn command_hint(code: &str) -> Option<&'static str> {
    match code {
        "invalid_pos" => Some("Copy positions from get_bars."),
        "no_beat_at" => Some("Use write_beat to create it."),
        "no_note_at" => Some("Use set_note to add it."),
        "no_next_bar" => Some("Use insert_bars to add a bar first."),
        "no_next_note" => Some("Write a note on that string in the following beat first."),
        "string_required" => Some("get_bars prints each note as string:fret."),
        "no_tuplet" => Some("get_bars prints the tuplet of each beat that is in one."),
        "voices_disabled" => Some("Call set_voices_enabled with enabled true first."),
        "voices_in_use" => Some("Empty voices 2 to 4 with clear_range first."),
        "cannot_delete_last_track" => Some("Add another track first."),
        "too_many_tracks" => Some("Delete a track first."),
        _ => None,
    }
}

pub(crate) fn conflict_hint() -> &'static str {
    CONFLICT_HINT
}

pub(crate) fn extend_object(map: &mut Map<String, Value>, value: Value) {
    if let Value::Object(fields) = value {
        map.extend(fields);
    }
}

pub(crate) fn touched_json(touched: &Touched, song: &Song) -> Value {
    serde_json::to_value(touched_bars(touched, song)).expect("touched bars serialize")
}

pub(crate) fn command_at(command: &Command) -> Value {
    match command {
        Command::WriteBeat(command) => beat_at(command.at),
        Command::SetNote(command) => {
            serde_json::to_value(command.at).expect("note position serializes")
        }
        Command::DeleteNote(command) => {
            serde_json::to_value(command.at).expect("note position serializes")
        }
        Command::SetDuration(command) => beat_at(command.at),
        Command::DeleteBeat(command) => beat_at(command.at),
        Command::SetTie(command) => {
            serde_json::to_value(command.at).expect("note position serializes")
        }
        Command::InsertBars(command) => json!({"bar": command.bar}),
        Command::DeleteBars(command) => json!({"bar": command.bar}),
        Command::ClearRange(command) => json!({
            "track": command.track,
            "voice": command.voice,
            "first_bar": command.first_bar,
            "last_bar": command.last_bar,
        }),
        Command::SetSongInfo(_) => json!({}),
        Command::SetTempo(command) => json!({"bar": command.bar}),
        Command::SetKey(command) => json!({"bar": command.bar}),
        Command::SetTimeSignature(command) => json!({"bar": command.bar}),
        Command::SetSection(command) => json!({"bar": command.bar}),
        Command::SetTrack(command) => json!({"track": command.track}),
        Command::MakeTuplet(command) => beat_at(command.at),
        Command::RemoveTuplet(command) => beat_at(command.at),
        Command::InsertTime(command) => beat_at(command.at),
        Command::DeleteTime(command) => beat_at(command.at),
        Command::SetTechnique(command) => note_or_beat_at(command.at, command.string),
        Command::ClearTechnique(command) => note_or_beat_at(command.at, command.string),
        Command::SetMark(command) => beat_at(command.at),
        Command::ClearMark(command) => beat_at(command.at),
        Command::SetRepeat(command) => json!({"bar": command.bar}),
        Command::SetEnding(command) => json!({"bar": command.bar}),
        Command::SetSwing(command) => json!({"bar": command.bar}),
        Command::SetSign(command) => json!({"bar": command.bar}),
        Command::ClearSign(command) => json!({"bar": command.bar}),
        Command::AddTrack(command) => command.at.map_or(json!({}), |at| json!({"track": at})),
        Command::DeleteTrack(command) => json!({"track": command.track}),
        Command::DuplicateTrack(command) => json!({"track": command.track}),
        Command::MoveTrack(command) => json!({"track": command.track, "to": command.to}),
        Command::SetVoicesEnabled(_) => json!({}),
    }
}

fn beat_at(at: tabslinger_core::BeatPosition) -> Value {
    serde_json::to_value(at).expect("beat position serializes")
}

fn note_or_beat_at(at: tabslinger_core::BeatPosition, string: Option<u8>) -> Value {
    match string {
        Some(string) => serde_json::to_value(NotePosition { beat: at, string })
            .expect("note position serializes"),
        None => beat_at(at),
    }
}

pub(crate) fn edit_success_map(
    open: &OpenDocument,
    label: &str,
    outcome: &Outcome,
) -> Map<String, Value> {
    let mut map = ok_map(open);
    map.insert("label".into(), json!(label));
    map.insert("changed".into(), json!(outcome.changed));
    map.insert(
        "touched".into(),
        touched_json(&outcome.touched, open.document().song()),
    );
    map.insert(
        "created".into(),
        serde_json::to_value(&outcome.created).expect("created positions serialize"),
    );
    map.insert(
        "replaced".into(),
        serde_json::to_value(&outcome.replaced).expect("replaced entries serialize"),
    );
    map.insert(
        "warnings".into(),
        serde_json::to_value(&outcome.warnings).expect("warnings serialize"),
    );
    insert_unfit(&mut map, &outcome.unfit);
    map
}

/// Notes a retune could not keep at their pitch; left out when there are none.
pub(crate) fn insert_unfit(map: &mut Map<String, Value>, unfit: &[NotePosition]) {
    if !unfit.is_empty() {
        map.insert(
            "unfit".into(),
            serde_json::to_value(unfit).expect("note positions serialize"),
        );
    }
}

pub(crate) fn outline_map(open: &OpenDocument) -> Map<String, Value> {
    let mut map = ok_map(open);
    let view = serde_json::to_value(outline(open.document().song())).expect("outline serializes");
    if let Value::Object(fields) = view {
        map.extend(fields);
    }
    map.insert(
        "path".into(),
        match open.path() {
            Some(path) => json!(path.to_string_lossy()),
            None => Value::Null,
        },
    );
    map.insert("dirty".into(), json!(open.is_dirty()));
    map
}

pub(crate) fn command_error_fields(map: &mut Map<String, Value>, error: &CommandError, at: Value) {
    map.insert("code".into(), json!(error.code()));
    map.insert("message".into(), json!(error.to_string()));
    map.insert("at".into(), at);
    if let Some(hint) = command_hint(error.code()) {
        map.insert("hint".into(), json!(hint));
    }
}
