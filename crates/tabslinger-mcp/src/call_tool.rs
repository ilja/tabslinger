//! Tool dispatch: run one MCP tool call against the open document.

use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use tabslinger_core::{
    AgentHistoryError, Author, Command, OpenDocument, decode_song, encode_song,
    looks_like_document, new_document_song,
};

use crate::args::{EditArgs, Guard, HistoryArgs, OpenArgs, SaveAsArgs};
use crate::arguments::unknown_in_call;
use crate::files;
use crate::replies::{
    agent_edits_disabled, command_at, command_hint, conflict_hint, edit_success_map, error_map,
    error_reply, invalid_arguments, ok_map, outline_map, reply, stale_revision, unknown_tool,
    wrong_document,
};
use crate::tool_table::{Run, ToolKind, tool};

/// What a tool call did to the open document, for the app's view.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Effect {
    /// Nothing changed (reads, errors, dry runs, no-op edits, save).
    None,
    /// The song changed; flash these bars (zero-based).
    Edited(tabslinger_core::Touched),
    /// new_document or open replaced the document.
    Replaced,
    /// The app is to do this and write the reply.
    Host(crate::HostRequest),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToolReply {
    /// MCP isError.
    pub is_error: bool,
    /// The tool result object.
    pub result: serde_json::Value,
    pub effect: Effect,
}

/// Run one MCP tool call against the app's open document: the same core commands a key
/// press runs, with Author::Agent. Pure except open/save/save_as and export_audio, which look
/// at the filesystem. Playing and exporting come back as [`Effect::Host`] for the app to do.
/// `allow_agent_edits == false` lets only Read tools run.
pub fn call_tool(
    open: &mut OpenDocument,
    allow_agent_edits: bool,
    tool_name: &str,
    arguments: Map<String, Value>,
) -> ToolReply {
    let Some(definition) = tool(tool_name) else {
        return unknown_tool(open, tool_name);
    };
    if definition.kind == ToolKind::Write && !allow_agent_edits {
        return agent_edits_disabled(open);
    }
    if let Some(message) = unknown_in_call(definition, &arguments) {
        return invalid_arguments(open, &message);
    }
    match definition.run {
        Run::Call(call) => call(open, arguments),
        Run::Edit(edit) => edit(open, definition.name, arguments),
    }
}

pub(crate) fn parse<T: DeserializeOwned>(arguments: Map<String, Value>) -> Result<T, String> {
    serde_json::from_value(Value::Object(arguments)).map_err(|error| error.to_string())
}

pub(crate) fn check_guard(open: &OpenDocument, guard: &Guard) -> Result<(), ToolReply> {
    if !open.is(&guard.document) {
        return Err(wrong_document(open, &guard.document));
    }
    if guard.expected_revision != open.document().revision() {
        return Err(stale_revision(open, guard.expected_revision));
    }
    Ok(())
}

pub(crate) fn check_read_document(
    open: &OpenDocument,
    document: Option<&str>,
) -> Result<(), ToolReply> {
    match document {
        Some(given) if !open.is(given) => Err(wrong_document(open, given)),
        _ => Ok(()),
    }
}

pub(crate) fn single_edit<C: DeserializeOwned>(
    open: &mut OpenDocument,
    label: &'static str,
    arguments: Map<String, Value>,
    wrap: fn(C) -> Command,
) -> ToolReply {
    let parsed: EditArgs<C> = match parse(arguments) {
        Ok(parsed) => parsed,
        Err(message) => return invalid_arguments(open, &message),
    };
    if let Err(reply) = check_guard(open, &parsed.guard) {
        return reply;
    }
    let command = wrap(parsed.command);
    let outcome = open.session_mut().edit_document(|document| {
        document
            .plan()
            .run(&command)
            .map(|plan| document.commit_plan(Author::Agent, label, plan))
    });
    match outcome {
        Ok(outcome) => {
            let effect = if outcome.changed {
                Effect::Edited(outcome.touched.clone())
            } else {
                Effect::None
            };
            let mut map = edit_success_map(open, label, &outcome);
            if let Some(track) = outcome.tracks.first() {
                map.insert("track".into(), json!(track));
            }
            reply(false, map, effect)
        }
        Err(error) => {
            let mut map = error_map(
                open,
                error.code(),
                &error.to_string(),
                command_hint(error.code()),
            );
            map.insert("at".into(), command_at(&command));
            reply(true, map, Effect::None)
        }
    }
}

pub(crate) fn history_tool(
    open: &mut OpenDocument,
    arguments: Map<String, Value>,
    redo: bool,
) -> ToolReply {
    let args: HistoryArgs = match parse(arguments) {
        Ok(args) => args,
        Err(message) => return invalid_arguments(open, &message),
    };
    if let Err(reply) = check_guard(open, &args.guard) {
        return reply;
    }
    let result = open.session_mut().edit_document(|document| {
        if redo {
            document.agent_redo(args.revision)
        } else {
            document.agent_undo(args.revision)
        }
    });
    match result {
        Ok(outcome) => {
            let effect = if outcome.outcome.changed {
                Effect::Edited(outcome.outcome.touched.clone())
            } else {
                Effect::None
            };
            let mut map = edit_success_map(open, &outcome.label, &outcome.outcome);
            map.insert(
                if redo { "redid" } else { "undid" }.into(),
                json!(outcome.target),
            );
            reply(false, map, effect)
        }
        Err(error) => {
            let hint = match error {
                AgentHistoryError::Conflict { .. } => Some(conflict_hint()),
                _ => None,
            };
            let mut map = error_map(open, error.code(), &error.to_string(), hint);
            if let AgentHistoryError::Conflict { target, later } = &error {
                map.insert("target".into(), json!(target));
                map.insert(
                    "later".into(),
                    json!({
                        "revision": later.revision,
                        "author": later.author.to_string(),
                        "label": later.label,
                    }),
                );
            }
            reply(true, map, Effect::None)
        }
    }
}
pub(crate) fn new_document_tool(
    open: &mut OpenDocument,
    arguments: Map<String, Value>,
) -> ToolReply {
    let guard: Guard = match parse(arguments) {
        Ok(guard) => guard,
        Err(message) => return invalid_arguments(open, &message),
    };
    if let Err(reply) = check_guard(open, &guard) {
        return reply;
    }
    if open.is_dirty() {
        return error_reply(
            open,
            "unsaved_changes",
            "The open document has unsaved changes.",
            Some("Save it with save or save_as first."),
        );
    }
    open.replace(new_document_song(), None);
    reply(false, outline_map(open), Effect::Replaced)
}

pub(crate) fn open_tool(open: &mut OpenDocument, arguments: Map<String, Value>) -> ToolReply {
    let args: OpenArgs = match parse(arguments) {
        Ok(args) => args,
        Err(message) => return invalid_arguments(open, &message),
    };
    if let Err(reply) = check_guard(open, &args.guard) {
        return reply;
    }
    if open.is_dirty() {
        return error_reply(
            open,
            "unsaved_changes",
            "The open document has unsaved changes.",
            Some("Save it with save or save_as first."),
        );
    }
    let path = match files::check_path(&args.path) {
        Ok(path) => path,
        Err(message) => return error_reply(open, "invalid_path", &message, None),
    };
    let text = match files::read(&path) {
        Ok(text) => text,
        Err(error) => {
            return error_reply(open, "file_error", &format!("{}: {error}", args.path), None);
        }
    };
    let song = match decode_song(&text) {
        Ok(song) => song,
        Err(error) => return error_reply(open, error.code(), &error.to_string(), None),
    };
    open.replace(song, Some(path));
    reply(false, outline_map(open), Effect::Replaced)
}

pub(crate) fn save_tool(open: &mut OpenDocument, arguments: Map<String, Value>) -> ToolReply {
    let guard: Guard = match parse(arguments) {
        Ok(guard) => guard,
        Err(message) => return invalid_arguments(open, &message),
    };
    if let Err(reply) = check_guard(open, &guard) {
        return reply;
    }
    let Some(path) = open.path().map(ToOwned::to_owned) else {
        return error_reply(
            open,
            "no_path",
            "The document has no file yet.",
            Some("Use save_as with an absolute path ending in .tabslinger."),
        );
    };
    let contents = encode_song(open.document().song());
    if let Err(error) = files::write_atomic(&path, &contents) {
        return error_reply(
            open,
            "file_error",
            &format!("{}: {error}", path.display()),
            None,
        );
    }
    let path_text = path.to_string_lossy().into_owned();
    let saved_revision = open.mark_saved(path);
    let mut map = ok_map(open);
    map.insert("path".into(), json!(path_text));
    map.insert("saved_revision".into(), json!(saved_revision));
    map.insert("dirty".into(), json!(false));
    reply(false, map, Effect::None)
}

pub(crate) fn save_as_tool(open: &mut OpenDocument, arguments: Map<String, Value>) -> ToolReply {
    let args: SaveAsArgs = match parse(arguments) {
        Ok(args) => args,
        Err(message) => return invalid_arguments(open, &message),
    };
    if let Err(reply) = check_guard(open, &args.guard) {
        return reply;
    }
    let path = match files::check_path(&args.path) {
        Ok(path) => path,
        Err(message) => return error_reply(open, "invalid_path", &message, None),
    };
    if files::exists(&path) {
        if !args.overwrite {
            return error_reply(
                open,
                "file_exists",
                &format!("{} exists.", args.path),
                Some("Pass overwrite true to replace it."),
            );
        }
        let text = match files::read(&path) {
            Ok(text) => text,
            Err(error) => {
                return error_reply(open, "file_error", &format!("{}: {error}", args.path), None);
            }
        };
        if !looks_like_document(&text) {
            return error_reply(
                open,
                "not_a_document",
                &format!(
                    "{} is not a TabSlinger document; it was not replaced.",
                    args.path
                ),
                None,
            );
        }
    }
    let contents = encode_song(open.document().song());
    if let Err(error) = files::write_atomic(&path, &contents) {
        return error_reply(open, "file_error", &format!("{}: {error}", args.path), None);
    }
    let saved_revision = open.mark_saved(path);
    let mut map = ok_map(open);
    map.insert("path".into(), json!(args.path));
    map.insert("saved_revision".into(), json!(saved_revision));
    map.insert("dirty".into(), json!(false));
    reply(false, map, Effect::None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tabslinger_core::{EditorKey, sample_song};

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    fn call(open: &mut OpenDocument, tool_name: &str, args: Value) -> ToolReply {
        let arguments = args.as_object().expect("object args").clone();
        call_tool(open, true, tool_name, arguments)
    }

    fn temp_dir() -> PathBuf {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("tsm-call-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn song_settings_batch_and_a_retune_reports_notes_that_no_longer_fit() {
        let mut open = OpenDocument::new(new_document_song());
        let reply = call(
            &mut open,
            "batch",
            json!({"document": "d1", "expected_revision": 0, "steps": [
                {"tool": "set_song_info", "title": "Song", "artist": "Me"},
                {"tool": "set_tempo", "bpm": 90},
                {"tool": "set_key", "bar": 3, "key": "Bb major"},
                {"tool": "set_time_signature", "bar": 4, "sig": "3/4"},
                {"tool": "set_section", "bar": 1, "name": "Intro"},
                {"tool": "write_beat", "bar": 1, "pos": "0", "length": "1/4",
                    "notes": [{"string": 5, "fret": 0}, {"string": 6, "fret": 0}]},
                {"tool": "set_track", "tuning": "open_e", "keep": "pitches"}
            ]}),
        );
        assert!(!reply.is_error, "{}", reply.result);
        assert_eq!(
            reply.result["unfit"],
            json!([{"track": 1, "bar": 1, "voice": 1, "pos": "0", "string": 5}])
        );
        let outline = call(&mut open, "get_outline", json!({})).result;
        assert_eq!(outline["artist"], "Me");
        assert_eq!(outline["tempo_changes"], json!([{"bar": 1, "bpm": 90}]));
        assert_eq!(
            outline["key_changes"],
            json!([{"bar": 1, "key": "C major"}, {"bar": 3, "key": "B♭ major"}])
        );
        assert_eq!(outline["tracks"][0]["tuning_preset"], "Open E");
        assert_eq!(outline["sections"], json!([{"bar": 1, "name": "Intro"}]));

        let reply = call(
            &mut open,
            "set_tempo",
            json!({"document": "d1", "expected_revision": 1, "bpm": 5}),
        );
        assert_eq!(reply.result["code"], "invalid_tempo");
    }

    #[test]
    fn get_outline_returns_the_document_outline() {
        let mut open = OpenDocument::new(sample_song());
        let reply = call(&mut open, "get_outline", json!({}));
        assert!(!reply.is_error, "{:?}", reply.result);
        assert_eq!(
            reply.result,
            json!({
                "ok": true,
                "document": "d1",
                "revision": 0,
                "path": null,
                "dirty": false,
                "title": "Night Signal",
                "subtitle": "Study for lead guitar",
                "tempo_changes": [{"bar": 1, "bpm": 96}],
                "artist": "",
                "key_changes": [{"bar": 1, "key": "E minor"}],
                "voices_enabled": false,
                "bar_count": 8,
                "tracks": [{
                    "track": 1,
                    "name": "Lead guitar · clean electric",
                    "instrument": "Clean electric",
                    "tuning": "standard",
                    "tuning_preset": "Standard",
                    "capo": 0,
                    "sound": "clean",
                    "double_take": false,
                    "volume": 80,
                    "muted": false,
                    "solo": false
                }],
                "time_signatures": [{"bar": 1, "meter": "4/4"}],
                "sections": [{"bar": 1, "name": "Intro"}]
            })
        );
        assert_eq!(reply.effect, Effect::None);
    }

    #[test]
    fn get_bars_text_and_json_shapes() {
        let mut open = OpenDocument::new(sample_song());
        let reply = call(
            &mut open,
            "get_bars",
            json!({"first_bar": 3, "last_bar": 4}),
        );
        assert!(!reply.is_error, "{:?}", reply.result);
        assert_eq!(reply.result["format"], "text");
        assert_eq!(
            reply.result["text"],
            "track 1 Lead guitar · clean electric\n\
bar 3 meter 4/4 key E minor tempo 96\n\
voice 1\n\
pos 0 length 1/4 notes 4:9\n\
pos 1/4 length 1/8 tuplet 3:2 notes 2:8\n\
pos 1/3 length 1/8 tuplet 3:2 notes 2:10\n\
pos 5/12 length 1/8 tuplet 3:2 notes 2:8\n\
pos 1/2 length 1/4 notes 3:9\n\
pos 3/4 length 1/8 notes 2:7\n\
pos 7/8 length 1/8 notes 3:9\n\
bar 4\n\
voice 1 short 1/8\n\
pos 0 length 1/4 notes 4:9\n\
pos 1/4 length 1/4 notes 3:8\n\
pos 1/2 length 1/4 notes 3:9\n\
pos 3/4 length 1/8 notes 2:8\n"
        );

        let reply = call(
            &mut open,
            "get_bars",
            json!({"first_bar": 4, "last_bar": 4, "format": "json"}),
        );
        assert!(!reply.is_error, "{:?}", reply.result);
        assert_eq!(reply.result["format"], "json");
        assert_eq!(reply.result["bars"][0]["voices"][0]["fill"], "-1/8");
    }

    #[test]
    fn get_cursor_reports_one_based_cursor_and_on_beat() {
        let mut open = OpenDocument::new(sample_song());
        let reply = call(&mut open, "get_cursor", json!({}));
        assert!(!reply.is_error, "{:?}", reply.result);
        assert_eq!(
            reply.result["cursor"],
            json!({"track": 1, "bar": 1, "voice": 1, "pos": "0", "string": 1})
        );
        assert_eq!(reply.result["on_beat"], true);
        assert_eq!(reply.result["selection"], Value::Null);
        assert_eq!(reply.result["active_track"], 1);
        assert_eq!(reply.result["active_voice"], 1);

        open.session_mut().press(EditorKey::ExtendRight).unwrap();
        let reply = call(&mut open, "get_cursor", json!({}));
        assert_eq!(
            reply.result["selection"],
            json!({
                "track": 1,
                "voice": 1,
                "from": {"bar": 1, "pos": "0"},
                "to": {"bar": 1, "pos": "1/8"}
            })
        );
    }

    #[test]
    fn unknown_tool_and_guard_errors_follow_the_check_order() {
        let mut open = OpenDocument::new(sample_song());
        let reply = call(&mut open, "nope", json!({}));
        assert!(reply.is_error);
        assert_eq!(reply.result["code"], "unknown_tool");
        assert_eq!(reply.result["message"], "There is no tool nope.");

        let reply = call(
            &mut open,
            "write_beat",
            json!({"document": "d1", "bar": 1, "pos": "0", "length": "1/4"}),
        );
        assert!(reply.is_error);
        assert_eq!(reply.result["code"], "invalid_arguments");
        assert_eq!(reply.result["hint"], "Check the tool's input schema.");
        assert!(
            reply.result["message"]
                .as_str()
                .unwrap()
                .contains("expected_revision")
        );

        let reply = call(&mut open, "get_outline", json!({"document": "d9"}));
        assert!(reply.is_error);
        assert_eq!(reply.result["code"], "wrong_document");
        assert_eq!(
            reply.result["message"],
            "Document d9 is not open; the open document is d1."
        );
        assert_eq!(reply.result["hint"], "Call get_outline.");

        let mut open = OpenDocument::new(sample_song());
        let arguments = json!({
            "document": "d1",
            "expected_revision": 0,
            "bar": 1,
            "pos": "0",
            "length": "1/4",
            "notes": [{"string": 1, "fret": 3}]
        })
        .as_object()
        .unwrap()
        .clone();
        let reply = call_tool(&mut open, false, "write_beat", arguments);
        assert!(reply.is_error);
        assert_eq!(reply.result["code"], "agent_edits_disabled");
        let reply = call_tool(&mut open, false, "get_outline", Map::new());
        assert!(!reply.is_error, "{:?}", reply.result);
    }

    #[test]
    fn set_note_on_a_missing_beat_returns_the_command_error_details() {
        let mut open = OpenDocument::new(sample_song());
        let reply = call(
            &mut open,
            "set_note",
            json!({
                "document": "d1",
                "expected_revision": 0,
                "bar": 2,
                "pos": "3/8",
                "string": 1,
                "fret": 5
            }),
        );
        assert!(reply.is_error);
        assert_eq!(reply.result["code"], "no_beat_at");
        assert_eq!(
            reply.result["message"],
            "No beat at bar 2 pos 3/8 voice 1. Beats there: 0, 1/2, 5/8, 3/4."
        );
        assert_eq!(
            reply.result["at"],
            json!({"track": 1, "bar": 2, "voice": 1, "pos": "3/8", "string": 1})
        );
        assert_eq!(reply.result["hint"], "Use write_beat to create it.");
        assert_eq!(reply.result["revision"], 0);
        assert_eq!(reply.effect, Effect::None);
    }

    #[test]
    fn batch_rolls_back_on_a_failed_step() {
        let mut open = OpenDocument::new(sample_song());
        let sample = sample_song();
        let reply = call(
            &mut open,
            "batch",
            json!({
                "document": "d1",
                "expected_revision": 0,
                "steps": [
                    {"tool": "write_beat", "bar": 1, "pos": "0", "length": "1/4",
                     "notes": [{"string": 1, "fret": 3}]},
                    {"tool": "write_beat", "bar": 9, "pos": "0", "length": "1/4",
                     "notes": [{"string": 1, "fret": 5}]}
                ]
            }),
        );
        assert!(reply.is_error);
        assert_eq!(reply.result["rolled_back"], true);
        assert_eq!(reply.result["failed_step"], 2);
        assert_eq!(reply.result["tool"], "write_beat");
        assert_eq!(reply.result["code"], "no_bar");
        assert_eq!(reply.result["revision"], 0);
        assert_eq!(open.document().song(), &sample);
        assert_eq!(open.document().revision(), 0);
        assert_eq!(reply.effect, Effect::None);
    }

    /// A chord no hand reaches, on beat one of each of `bars` new bars.
    fn stretched_bars(open: &OpenDocument, bars: u32) -> Value {
        let mut steps = vec![json!({"tool": "insert_bars", "bar": 1, "count": bars})];
        steps.extend((1..=bars).map(|bar| {
            json!({"tool": "write_beat", "bar": bar, "pos": "0", "length": "1",
                "notes": [{"string": 5, "fret": 1}, {"string": 2, "fret": 9}]})
        }));
        json!({"document": open.id().to_string(), "expected_revision": 0, "steps": steps})
    }

    #[test]
    fn batch_warns_about_at_most_20_unplayable_places_and_validate_lists_them_by_range() {
        let mut open = OpenDocument::new(tabslinger_core::new_document_song());
        let mut args = stretched_bars(&open, 25);
        args["require_complete"] = json!(true);
        for dry_run in [true, false] {
            args["dry_run"] = json!(dry_run);
            let reply = call(&mut open, "batch", args.clone());
            assert!(!reply.is_error, "{:?}", reply.result);
            let warnings = reply.result["warnings"].as_array().unwrap();
            assert_eq!(warnings.len(), 20, "dry_run {dry_run}");
            assert_eq!(warnings[0]["code"], "stretch");
        }

        let reply = call(
            &mut open,
            "validate",
            json!({"first_bar": 2, "last_bar": 3}),
        );
        assert_eq!(reply.result["playability"].as_array().unwrap().len(), 2);
        assert_eq!(reply.result["fill_warnings"], json!([]));
        assert_eq!(reply.result["truncated"], 0);
        let reply = call(&mut open, "validate", json!({"first_bar": 99}));
        assert!(reply.is_error);
    }

    #[test]
    fn an_unknown_argument_is_refused_with_the_valid_ones() {
        let mut open = OpenDocument::new(sample_song());
        let reply = call(&mut open, "get_bars", json!({"from": 2, "to": 3}));
        assert!(reply.is_error);
        assert_eq!(reply.result["code"], "invalid_arguments");
        assert_eq!(
            reply.result["message"],
            "get_bars has no argument from, to. Its arguments are document, first_bar, format, last_bar, track."
        );

        let reply = call(
            &mut open,
            "set_tempo",
            json!({"document": "d1", "expected_revision": 0, "bpm": 90, "tempo": 90}),
        );
        assert_eq!(
            reply.result["code"], "invalid_arguments",
            "{}",
            reply.result
        );
        assert_eq!(open.document().revision(), 0);
    }

    #[test]
    fn an_unknown_argument_in_a_batch_step_rolls_the_batch_back() {
        let mut open = OpenDocument::new(sample_song());
        for (tool_name, bad) in [("set_tempo", "beats"), ("get_bars", "from")] {
            let mut step = json!({"tool": tool_name});
            step[bad] = json!(1);
            if tool_name == "set_tempo" {
                step["bpm"] = json!(90);
            }
            let reply = call(
                &mut open,
                "batch",
                json!({"document": "d1", "expected_revision": 0,
                    "steps": [{"tool": "set_tempo", "bpm": 80}, step]}),
            );
            assert_eq!(
                reply.result["code"], "invalid_arguments",
                "{}",
                reply.result
            );
            assert_eq!(reply.result["failed_step"], 2);
            let message = reply.result["message"].as_str().unwrap();
            assert!(
                message.starts_with(&format!("{tool_name} has no argument {bad}.")),
                "{message}"
            );
        }
        assert_eq!(open.document().revision(), 0);
    }

    #[test]
    fn batch_rejects_more_than_500_steps() {
        let mut open = OpenDocument::new(sample_song());
        let steps: Vec<Value> = (0..501).map(|_| json!({"tool": "validate"})).collect();
        let reply = call(
            &mut open,
            "batch",
            json!({"document": "d1", "expected_revision": 0, "steps": steps}),
        );
        assert!(reply.is_error);
        assert_eq!(reply.result["code"], "too_many_steps");
        assert_eq!(
            reply.result["message"],
            "A batch takes at most 500 steps; this one has 501."
        );
        assert_eq!(reply.result["hint"], "Split it into several batches.");
    }

    #[test]
    fn batch_rejects_non_batchable_tools() {
        for tool_name in ["undo", "batch"] {
            let mut open = OpenDocument::new(sample_song());
            let reply = call(
                &mut open,
                "batch",
                json!({
                    "document": "d1",
                    "expected_revision": 0,
                    "steps": [{"tool": tool_name}]
                }),
            );
            assert!(reply.is_error, "{tool_name}");
            assert_eq!(reply.result["code"], "not_batchable", "{tool_name}");
            assert_eq!(
                reply.result["message"],
                format!("{tool_name} cannot run inside a batch.")
            );
        }
    }

    #[test]
    fn batch_of_only_reads_changes_nothing() {
        let mut open = OpenDocument::new(sample_song());
        let reply = call(
            &mut open,
            "batch",
            json!({
                "document": "d1",
                "expected_revision": 0,
                "steps": [
                    {"tool": "get_bars", "first_bar": 1, "last_bar": 1},
                    {"tool": "validate"}
                ]
            }),
        );
        assert!(!reply.is_error, "{:?}", reply.result);
        assert_eq!(reply.result["changed"], false);
        assert_eq!(reply.result["revision"], 0);
        assert_eq!(reply.result["dry_run"], false);
        assert_eq!(reply.result["reads"].as_array().unwrap().len(), 2);
        assert_eq!(reply.result["reads"][0]["step"], 1);
        assert_eq!(reply.result["reads"][0]["tool"], "get_bars");
        assert_eq!(reply.result["reads"][0]["format"], "text");
        assert_eq!(reply.result["reads"][1]["step"], 2);
        assert_eq!(reply.result["reads"][1]["tool"], "validate");
        assert!(open.document().history().is_empty());
        assert_eq!(reply.effect, Effect::None);
    }

    #[test]
    fn batch_dry_run_reports_touched_without_changing_the_document() {
        let mut open = OpenDocument::new(sample_song());
        let sample = sample_song();
        let reply = call(
            &mut open,
            "batch",
            json!({
                "document": "d1",
                "expected_revision": 0,
                "dry_run": true,
                "steps": [
                    {"tool": "write_beat", "bar": 1, "pos": "0", "length": "1/4",
                     "notes": [{"string": 1, "fret": 3}]}
                ]
            }),
        );
        assert!(!reply.is_error, "{:?}", reply.result);
        assert_eq!(reply.result["dry_run"], true);
        assert_eq!(reply.result["revision"], 0);
        assert_eq!(reply.result["changed"], true);
        assert_eq!(reply.result["touched"], json!([{"track": 1, "bars": [1]}]));
        assert_eq!(open.document().song(), &sample);
        assert_eq!(reply.effect, Effect::None);
    }

    #[test]
    fn batch_require_complete_rolls_back_short_bars() {
        let mut open = OpenDocument::new(sample_song());
        let reply = call(
            &mut open,
            "batch",
            json!({
                "document": "d1",
                "expected_revision": 0,
                "require_complete": true,
                "steps": [
                    {"tool": "write_beat", "bar": 4, "pos": "0", "length": "1/4",
                     "notes": [{"string": 1, "fret": 3}]}
                ]
            }),
        );
        assert!(reply.is_error);
        assert_eq!(reply.result["code"], "incomplete_bars");
        assert_eq!(
            reply.result["message"],
            "require_complete: 1 touched bars are short or long. Nothing was applied."
        );
        assert_eq!(reply.result["rolled_back"], true);
        assert!(
            reply.result["warnings"]
                .as_array()
                .is_some_and(|w| !w.is_empty())
        );
        assert_eq!(reply.result["revision"], 0);
        assert_eq!(reply.effect, Effect::None);
    }

    #[test]
    fn save_without_a_path_fails_with_no_path_and_save_as_checks_paths() {
        let mut open = OpenDocument::new(sample_song());
        let reply = call(
            &mut open,
            "save",
            json!({"document": "d1", "expected_revision": 0}),
        );
        assert!(reply.is_error);
        assert_eq!(reply.result["code"], "no_path");
        assert_eq!(reply.result["message"], "The document has no file yet.");
        assert_eq!(
            reply.result["hint"],
            "Use save_as with an absolute path ending in .tabslinger."
        );

        let reply = call(
            &mut open,
            "save_as",
            json!({"document": "d1", "expected_revision": 0, "path": "solo.tabslinger"}),
        );
        assert!(reply.is_error);
        assert_eq!(reply.result["code"], "invalid_path");
        assert_eq!(
            reply.result["message"],
            "solo.tabslinger is not an absolute path ending in .tabslinger."
        );

        let dir = temp_dir();
        let path = dir.join("solo.txt");
        let reply = call(
            &mut open,
            "save_as",
            json!({
                "document": "d1",
                "expected_revision": 0,
                "path": path.to_string_lossy()
            }),
        );
        assert!(reply.is_error);
        assert_eq!(reply.result["code"], "invalid_path");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_as_writes_and_checks_existing_files() {
        let dir = temp_dir();
        let path = dir.join("solo.tabslinger");
        let path_text = path.to_string_lossy().into_owned();
        let mut open = OpenDocument::new(sample_song());

        let reply = call(
            &mut open,
            "save_as",
            json!({"document": "d1", "expected_revision": 0, "path": path_text}),
        );
        assert!(!reply.is_error, "{:?}", reply.result);
        assert_eq!(reply.result["path"], path_text);
        assert_eq!(reply.result["saved_revision"], 0);
        assert_eq!(reply.result["dirty"], false);
        assert_eq!(reply.result["document"], "d1");
        assert!(!open.is_dirty());
        assert_eq!(open.path(), Some(path.as_path()));
        let saved = fs::read_to_string(&path).unwrap();
        assert_eq!(decode_song(&saved).unwrap(), sample_song());

        let reply = call(
            &mut open,
            "save_as",
            json!({"document": "d1", "expected_revision": 0, "path": path_text}),
        );
        assert!(reply.is_error);
        assert_eq!(reply.result["code"], "file_exists");
        assert_eq!(reply.result["message"], format!("{path_text} exists."));
        assert_eq!(reply.result["hint"], "Pass overwrite true to replace it.");

        let reply = call(
            &mut open,
            "save_as",
            json!({
                "document": "d1",
                "expected_revision": 0,
                "path": path_text,
                "overwrite": true
            }),
        );
        assert!(!reply.is_error, "{:?}", reply.result);

        let names: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["solo.tabslinger".to_string()]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_as_refuses_to_overwrite_a_non_document() {
        let dir = temp_dir();
        let path = dir.join("notes.tabslinger");
        let path_text = path.to_string_lossy().into_owned();
        fs::write(&path, "hello").unwrap();
        let mut open = OpenDocument::new(sample_song());
        let reply = call(
            &mut open,
            "save_as",
            json!({
                "document": "d1",
                "expected_revision": 0,
                "path": path_text,
                "overwrite": true
            }),
        );
        assert!(reply.is_error);
        assert_eq!(reply.result["code"], "not_a_document");
        assert_eq!(
            reply.result["message"],
            format!("{path_text} is not a TabSlinger document; it was not replaced.")
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "hello");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn open_reads_a_saved_file_and_rejects_bad_versions() {
        let dir = temp_dir();
        let path = dir.join("solo.tabslinger");
        let path_text = path.to_string_lossy().into_owned();
        let mut open = OpenDocument::new(sample_song());
        let reply = call(
            &mut open,
            "save_as",
            json!({"document": "d1", "expected_revision": 0, "path": path_text}),
        );
        assert!(!reply.is_error, "{:?}", reply.result);

        let reply = call(
            &mut open,
            "new_document",
            json!({"document": "d1", "expected_revision": 0}),
        );
        assert!(!reply.is_error, "{:?}", reply.result);
        assert_eq!(reply.result["document"], "d2");
        assert_eq!(reply.result["revision"], 0);
        assert_eq!(reply.result["bar_count"], 4);
        assert_eq!(reply.effect, Effect::Replaced);

        let reply = call(
            &mut open,
            "open",
            json!({"document": "d2", "expected_revision": 0, "path": path_text}),
        );
        assert!(!reply.is_error, "{:?}", reply.result);
        assert_eq!(reply.result["document"], "d3");
        assert_eq!(reply.result["path"], path_text);
        assert_eq!(reply.result["dirty"], false);
        assert_eq!(open.document().song(), &sample_song());
        assert_eq!(open.path(), Some(path.as_path()));
        assert_eq!(reply.effect, Effect::Replaced);

        let bad = dir.join("bad.tabslinger");
        fs::write(&bad, "{\"format_version\":9}").unwrap();
        let bad_text = bad.to_string_lossy().into_owned();
        let reply = call(
            &mut open,
            "open",
            json!({"document": "d3", "expected_revision": 0, "path": bad_text}),
        );
        assert!(reply.is_error);
        assert_eq!(reply.result["code"], "unsupported_format_version");
        assert_eq!(
            reply.result["message"],
            "The file has format_version 9; this TabSlinger reads version 1."
        );
        assert_eq!(reply.result["document"], "d3");
        assert_eq!(reply.result["revision"], 0);
        let _ = fs::remove_dir_all(&dir);
    }
}
