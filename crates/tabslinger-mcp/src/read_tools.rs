//! Read tool dispatch: outline, bars, cursor, validate and history.

use serde_json::{Map, Value, json};
use tabslinger_core::{
    BarsView, EditorSession, OpenDocument, StepKind, bars_text, bars_view, validate,
};

use crate::args::{
    BarsFormat, BarsQuery, GetBarsArgs, GetHistoryArgs, ReadArgs, ValidateArgs, ValidateQuery,
};
use crate::call_tool::{Effect, ToolReply};
use crate::call_tool::{check_read_document, parse};
use crate::replies::{
    command_hint, error_reply, extend_object, invalid_arguments, ok_map, outline_map, reply,
    touched_json,
};

pub(crate) fn read_outline(open: &mut OpenDocument, arguments: Map<String, Value>) -> ToolReply {
    let args: ReadArgs = match parse(arguments) {
        Ok(args) => args,
        Err(message) => return invalid_arguments(open, &message),
    };
    if let Err(reply) = check_read_document(open, args.document.as_deref()) {
        return reply;
    }
    reply(false, outline_map(open), Effect::None)
}

pub(crate) fn bars_payload(query: &BarsQuery, view: &BarsView) -> Value {
    match query.format {
        BarsFormat::Text => json!({"format": "text", "text": bars_text(view)}),
        BarsFormat::Json => {
            let mut map = Map::new();
            map.insert("format".into(), json!("json"));
            extend_object(
                &mut map,
                serde_json::to_value(view).expect("bars view serializes"),
            );
            Value::Object(map)
        }
    }
}

pub(crate) fn read_bars(open: &mut OpenDocument, arguments: Map<String, Value>) -> ToolReply {
    let args: GetBarsArgs = match parse(arguments) {
        Ok(args) => args,
        Err(message) => return invalid_arguments(open, &message),
    };
    if let Err(reply) = check_read_document(open, args.document.as_deref()) {
        return reply;
    }
    match bars_view(
        open.document().song(),
        args.query.track,
        args.query.first_bar,
        args.query.last_bar,
    ) {
        Ok(view) => {
            let mut map = ok_map(open);
            extend_object(&mut map, bars_payload(&args.query, &view));
            reply(false, map, Effect::None)
        }
        Err(error) => error_reply(
            open,
            error.code(),
            &error.to_string(),
            command_hint(error.code()),
        ),
    }
}

pub(crate) fn read_cursor(open: &mut OpenDocument, arguments: Map<String, Value>) -> ToolReply {
    let args: ReadArgs = match parse(arguments) {
        Ok(args) => args,
        Err(message) => return invalid_arguments(open, &message),
    };
    if let Err(reply) = check_read_document(open, args.document.as_deref()) {
        return reply;
    }
    let cursor = open.session().cursor();
    let song = open.document().song();
    let on_beat = song
        .tracks
        .get(cursor.track)
        .and_then(|track| track.bars.get(cursor.bar))
        .and_then(|bar| bar.voices.get(cursor.voice))
        .is_some_and(|voice| voice.beat_at(cursor.pos).is_some());
    let mut map = ok_map(open);
    map.insert(
        "cursor".into(),
        json!({
            "track": cursor.track + 1,
            "bar": cursor.bar + 1,
            "voice": cursor.voice + 1,
            "pos": cursor.pos,
            "string": cursor.string,
        }),
    );
    map.insert("on_beat".into(), json!(on_beat));
    map.insert("selection".into(), selection_json(open.session()));
    map.insert("active_track".into(), json!(cursor.track + 1));
    map.insert("active_voice".into(), json!(cursor.voice + 1));
    reply(false, map, Effect::None)
}

/// The selected beat range, 1-based like the cursor, or null.
fn selection_json(session: &EditorSession) -> Value {
    session.selection().map_or(Value::Null, |selection| {
        let (from, to) = selection.range();
        let cursor = session.cursor();
        json!({
            "track": cursor.track + 1,
            "voice": cursor.voice + 1,
            "from": {"bar": from.bar + 1, "pos": from.pos},
            "to": {"bar": to.bar + 1, "pos": to.pos},
        })
    })
}

pub(crate) fn read_validate(open: &mut OpenDocument, arguments: Map<String, Value>) -> ToolReply {
    let args: ValidateArgs = match parse(arguments) {
        Ok(args) => args,
        Err(message) => return invalid_arguments(open, &message),
    };
    if let Err(reply) = check_read_document(open, args.document.as_deref()) {
        return reply;
    }
    let ValidateQuery {
        first_bar,
        last_bar,
    } = args.query;
    let view = match validate(open.document().song(), first_bar, last_bar) {
        Ok(view) => view,
        Err(error) => {
            return error_reply(
                open,
                error.code(),
                &error.to_string(),
                command_hint(error.code()),
            );
        }
    };
    let mut map = ok_map(open);
    extend_object(
        &mut map,
        serde_json::to_value(&view).expect("validate view serializes"),
    );
    reply(false, map, Effect::None)
}

pub(crate) fn read_history(open: &mut OpenDocument, arguments: Map<String, Value>) -> ToolReply {
    let args: GetHistoryArgs = match parse(arguments) {
        Ok(args) => args,
        Err(message) => return invalid_arguments(open, &message),
    };
    if let Err(reply) = check_read_document(open, args.document.as_deref()) {
        return reply;
    }
    let limit = usize::try_from(args.limit.clamp(1, 500)).unwrap_or(500);
    let song = open.document().song();
    let history = open.document().history();
    let mut entries = Vec::new();
    for info in history.iter().rev().take(limit) {
        let mut entry = Map::new();
        entry.insert("revision".into(), json!(info.revision));
        entry.insert("author".into(), json!(info.author.to_string()));
        entry.insert("label".into(), json!(info.label));
        match info.kind {
            StepKind::Edit => {
                entry.insert("kind".into(), json!("edit"));
            }
            StepKind::Undo { of } => {
                entry.insert("kind".into(), json!("undo"));
                entry.insert("of".into(), json!(of));
            }
            StepKind::Redo { of } => {
                entry.insert("kind".into(), json!("redo"));
                entry.insert("of".into(), json!(of));
            }
        }
        entry.insert("applied".into(), json!(info.applied));
        entry.insert("undone".into(), json!(info.undone));
        entry.insert("touched".into(), touched_json(&info.touched, song));
        entries.push(Value::Object(entry));
    }
    let mut map = ok_map(open);
    map.insert("history".into(), Value::Array(entries));
    reply(false, map, Effect::None)
}
