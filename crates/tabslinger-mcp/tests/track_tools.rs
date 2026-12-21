//! The track and voice tools, their replies and the reads that show them.

use serde_json::{Value, json};
use tabslinger_core::{OpenDocument, decode_song, encode_song, new_document_song};
use tabslinger_mcp::{ToolReply, call_tool};

fn call(open: &mut OpenDocument, tool: &str, mut arguments: Value) -> ToolReply {
    let map = arguments.as_object_mut().unwrap();
    map.insert("document".into(), json!(open.id().to_string()));
    if !tool.starts_with("get_") && tool != "validate" {
        map.insert(
            "expected_revision".into(),
            json!(open.document().revision()),
        );
    }
    call_tool(open, true, tool, map.clone())
}

fn ok(open: &mut OpenDocument, tool: &str, arguments: Value) -> Value {
    let reply = call(open, tool, arguments);
    assert!(!reply.is_error, "{tool}: {}", reply.result);
    reply.result
}

fn code(open: &mut OpenDocument, tool: &str, arguments: Value) -> Value {
    let reply = call(open, tool, arguments);
    assert!(reply.is_error, "{tool}: {}", reply.result);
    reply.result["code"].clone()
}

fn write(track: u32, voice: u32) -> Value {
    json!({"track": track, "bar": 1, "voice": voice, "pos": "0", "length": "1/4",
        "notes": [{"string": 1, "fret": 5}]})
}

#[test]
fn an_agent_adds_moves_and_deletes_tracks() {
    let mut open = OpenDocument::new(new_document_song());
    let added = ok(
        &mut open,
        "add_track",
        json!({"name": "Bass", "tuning": "drop_d", "capo": 2}),
    );
    assert_eq!(added["track"], 2);
    let moved = ok(&mut open, "move_track", json!({"track": 2, "to": 1}));
    assert_eq!(moved["track"], 1);
    assert_eq!(moved["touched"].as_array().unwrap().len(), 2);
    ok(&mut open, "write_beat", write(1, 1));

    let outline = ok(&mut open, "get_outline", json!({}));
    assert_eq!(outline["voices_enabled"], false);
    assert_eq!(outline["tracks"][0]["name"], "Bass");
    assert_eq!(outline["tracks"][0]["tuning_preset"], "Drop D");
    assert_eq!(outline["tracks"][0]["capo"], 2);

    ok(&mut open, "delete_track", json!({"track": 2}));
    assert_eq!(
        code(&mut open, "delete_track", json!({"track": 1})),
        "cannot_delete_last_track"
    );
}

#[test]
fn voices_are_enabled_in_a_batch_read_back_and_saved() {
    let mut open = OpenDocument::new(new_document_song());
    assert_eq!(
        code(&mut open, "write_beat", write(1, 2)),
        "voices_disabled"
    );
    let mut second = write(2, 2);
    second["tool"] = json!("write_beat");
    let batch = ok(
        &mut open,
        "batch",
        json!({"steps": [
            {"tool": "add_track", "name": "Bass"},
            {"tool": "set_voices_enabled", "enabled": true},
            second,
        ]}),
    );
    assert_eq!(batch["tracks"], json!([2]));
    assert_eq!(
        code(&mut open, "set_voices_enabled", json!({"enabled": false})),
        "voices_in_use"
    );

    let bars = ok(&mut open, "get_bars", json!({"track": 2, "last_bar": 1}));
    let text = bars["text"].as_str().unwrap();
    assert!(text.contains("voice 2 short 3/4\npos 0"), "{text}");
    let warnings = ok(&mut open, "validate", json!({}))["fill_warnings"].clone();
    assert!(
        warnings
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["track"] == 2 && w["voice"] == 2),
        "{warnings}"
    );

    let song = open.document().song();
    assert_eq!(&decode_song(&encode_song(song)).unwrap(), song);
}
