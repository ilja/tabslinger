//! The notes-only release test: the agent writes, fixes, undoes, redoes and saves while
//! the user edits another bar.

use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{Value, json};
use tabslinger_core::{
    Cursor, EditorKey, Fraction, Fret, OpenDocument, decode_song, new_document_song,
};
use tabslinger_mcp::{ToolReply, call_tool};

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn call(open: &mut OpenDocument, tool: &str, args: Value) -> ToolReply {
    let arguments = args.as_object().expect("object args").clone();
    call_tool(open, true, tool, arguments)
}

fn user_press(open: &mut OpenDocument, bar: usize, pos: Fraction, string: u8, digit: u8) {
    open.session_mut().set_cursor(Cursor {
        track: 0,
        bar: bar - 1,
        voice: 0,
        pos,
        string,
    });
    open.session_mut()
        .press(EditorKey::Digit(digit))
        .expect("user key edit succeeds");
}

fn fret_at(open: &OpenDocument, bar: usize, pos: Fraction, string: u8) -> Option<Fret> {
    let song = open.document().song();
    let bar = song.tracks.first()?.bars.get(bar)?;
    let voice = bar.voices.first()?;
    let index = voice.beat_at(pos)?;
    voice.beats[index]
        .content
        .notes()
        .find(|note| note.string == string)
        .map(|note| note.fret)
}

fn expected_warnings_short() -> Value {
    json!([{
        "track": 1,
        "bar": 2,
        "voice": 1,
        "code": "bar_short",
        "delta": "-1/4"
    }])
}

fn steps() -> Value {
    json!([
        {"tool": "write_beat", "bar": 1, "pos": "0", "length": "1/4",
         "notes": [{"string": 3, "fret": 7}, {"string": 2, "fret": 8}]},
        {"tool": "write_beat", "bar": 1, "pos": "1/4", "length": "1/4", "notes": []},
        {"tool": "write_beat", "bar": 1, "pos": "1/2", "length": "1/8", "tuplet": "3:2",
         "notes": [{"string": 3, "fret": 7}]},
        {"tool": "write_beat", "bar": 1, "pos": "7/12", "length": "1/8", "tuplet": "3:2",
         "notes": [{"string": 3, "fret": 9}]},
        {"tool": "write_beat", "bar": 1, "pos": "2/3", "length": "1/8", "tuplet": "3:2",
         "notes": [{"string": 3, "fret": 7}]},
        {"tool": "write_beat", "bar": 1, "pos": "3/4", "length": "1/2",
         "notes": [{"string": 2, "fret": 8}]},
        {"tool": "write_beat", "bar": 2, "pos": "1/4", "length": "1/2",
         "notes": [{"string": 1, "fret": 5}]},
        {"tool": "write_beat", "bar": 3, "pos": "0", "length": "1",
         "notes": [{"string": 6, "fret": 0}]},
        {"tool": "write_beat", "bar": 4, "pos": "0", "length": "1",
         "notes": [{"string": 5, "fret": 3}]},
        {"tool": "get_bars", "first_bar": 1, "last_bar": 2}
    ])
}

fn expected_batch_text() -> &'static str {
    "track 1 Guitar\n\
bar 1 meter 4/4 key C major tempo 120\n\
voice 1\n\
pos 0 length 1/4 notes 2:8 3:7\n\
pos 1/4 length 1/4 rest\n\
pos 1/2 length 1/8 tuplet 3:2 notes 3:7\n\
pos 7/12 length 1/8 tuplet 3:2 notes 3:9\n\
pos 2/3 length 1/8 tuplet 3:2 notes 3:7\n\
pos 3/4 length 1/4 notes 2:8\n\
bar 2\n\
voice 1 short 1/4\n\
pos 0 length 1/4 notes 2:8~\n\
pos 1/4 length 1/2 notes 1:5\n"
}

#[test]
fn agent_writes_fixes_undoes_redoes_and_saves_while_the_user_edits() {
    let mut open = OpenDocument::new(new_document_song());

    // 1. New document, and the old id is rejected.
    let reply = call(
        &mut open,
        "new_document",
        json!({"document": "d1", "expected_revision": 0}),
    );
    assert!(!reply.is_error, "{:?}", reply.result);
    assert_eq!(reply.result["ok"], true);
    assert_eq!(reply.result["document"], "d2");
    assert_eq!(reply.result["revision"], 0);
    assert_eq!(reply.result["bar_count"], 4);
    let reply = call(
        &mut open,
        "write_beat",
        json!({
            "document": "d1",
            "expected_revision": 0,
            "bar": 1,
            "pos": "0",
            "length": "1/4",
            "notes": [{"string": 1, "fret": 3}]
        }),
    );
    assert!(reply.is_error);
    assert_eq!(reply.result["code"], "wrong_document");

    // 2. Write the solo as one batch with a text read.
    let reply = call(
        &mut open,
        "batch",
        json!({
            "document": "d2",
            "expected_revision": 0,
            "label": "Solo bars 1-4",
            "steps": steps()
        }),
    );
    assert!(!reply.is_error, "{:?}", reply.result);
    assert_eq!(reply.result["document"], "d2");
    assert_eq!(reply.result["revision"], 1);
    assert_eq!(reply.result["label"], "Solo bars 1-4");
    assert_eq!(reply.result["changed"], true);
    assert_eq!(reply.result["dry_run"], false);
    assert_eq!(
        reply.result["touched"],
        json!([{"track": 1, "bars": [1, 2, 3, 4]}])
    );
    assert_eq!(
        reply.result["created"],
        json!([
            {"track": 1, "bar": 1, "voice": 1, "pos": "0"},
            {"track": 1, "bar": 1, "voice": 1, "pos": "1/4"},
            {"track": 1, "bar": 1, "voice": 1, "pos": "1/2"},
            {"track": 1, "bar": 1, "voice": 1, "pos": "7/12"},
            {"track": 1, "bar": 1, "voice": 1, "pos": "2/3"},
            {"track": 1, "bar": 1, "voice": 1, "pos": "3/4"},
            {"track": 1, "bar": 2, "voice": 1, "pos": "0"},
            {"track": 1, "bar": 2, "voice": 1, "pos": "1/4"},
            {"track": 1, "bar": 3, "voice": 1, "pos": "0"},
            {"track": 1, "bar": 4, "voice": 1, "pos": "0"}
        ])
    );
    assert_eq!(reply.result["replaced"], json!([]));
    assert_eq!(reply.result["warnings"], expected_warnings_short());
    let reads = reply.result["reads"].as_array().unwrap();
    assert_eq!(reads.len(), 1);
    assert_eq!(reads[0]["step"], 10);
    assert_eq!(reads[0]["tool"], "get_bars");
    assert_eq!(reads[0]["format"], "text");
    assert_eq!(reads[0]["text"], expected_batch_text());

    // 3. Validate, then fix the short bar 2.
    let reply = call(&mut open, "validate", json!({}));
    assert!(!reply.is_error, "{:?}", reply.result);
    assert_eq!(reply.result["fill_warnings"], expected_warnings_short());
    let reply = call(
        &mut open,
        "write_beat",
        json!({
            "document": "d2",
            "expected_revision": 1,
            "bar": 2,
            "pos": "3/4",
            "length": "1/4",
            "notes": [{"string": 1, "fret": 7}]
        }),
    );
    assert!(!reply.is_error, "{:?}", reply.result);
    assert_eq!(reply.result["revision"], 2);
    assert_eq!(reply.result["touched"], json!([{"track": 1, "bars": [2]}]));
    assert_eq!(reply.result["warnings"], json!([]));
    assert_eq!(
        reply.result["created"],
        json!([{"track": 1, "bar": 2, "voice": 1, "pos": "3/4"}])
    );
    let reply = call(&mut open, "validate", json!({}));
    assert_eq!(reply.result["fill_warnings"], json!([]));

    // 4. The user edits a different bar.
    user_press(&mut open, 4, Fraction::ZERO, 5, 5);
    assert_eq!(open.document().revision(), 3);
    assert_eq!(
        open.document().history().last().unwrap().label,
        "Write fret 5"
    );
    assert_eq!(fret_at(&open, 3, Fraction::ZERO, 5), Some(Fret::Number(5)));

    // 5. A stale expected_revision changes nothing.
    let before = open.document().song().clone();
    let reply = call(
        &mut open,
        "undo",
        json!({"document": "d2", "expected_revision": 2, "revision": 2}),
    );
    assert!(reply.is_error);
    assert_eq!(reply.result["code"], "stale_revision");
    assert_eq!(reply.result["document"], "d2");
    assert_eq!(reply.result["revision"], 3);
    assert_eq!(reply.result["changed"], json!([{"track": 1, "bars": [4]}]));
    assert_eq!(
        reply.result["hint"],
        "Read the changed bars, then retry with expected_revision 3."
    );
    assert_eq!(open.document().revision(), 3);
    assert_eq!(open.document().song(), &before);

    // 6. Undo the fix; the user's bar 4 edit survives.
    let reply = call(&mut open, "get_outline", json!({}));
    assert_eq!(reply.result["revision"], 3);
    let reply = call(
        &mut open,
        "undo",
        json!({"document": "d2", "expected_revision": 3, "revision": 2}),
    );
    assert!(!reply.is_error, "{:?}", reply.result);
    assert_eq!(reply.result["revision"], 4);
    assert_eq!(reply.result["label"], "Undo write_beat");
    assert_eq!(reply.result["undid"], 2);
    assert_eq!(reply.result["touched"], json!([{"track": 1, "bars": [2]}]));
    assert_eq!(reply.result["warnings"], expected_warnings_short());
    assert_eq!(fret_at(&open, 1, Fraction::new(3, 4), 1), None);
    assert_eq!(fret_at(&open, 3, Fraction::ZERO, 5), Some(Fret::Number(5)));

    // 7. Redo the fix; the user's bar 4 edit still survives.
    let reply = call(
        &mut open,
        "redo",
        json!({"document": "d2", "expected_revision": 4, "revision": 2}),
    );
    assert!(!reply.is_error, "{:?}", reply.result);
    assert_eq!(reply.result["revision"], 5);
    assert_eq!(reply.result["label"], "Redo write_beat");
    assert_eq!(reply.result["redid"], 2);
    assert_eq!(reply.result["touched"], json!([{"track": 1, "bars": [2]}]));
    assert_eq!(reply.result["warnings"], json!([]));
    assert_eq!(
        fret_at(&open, 1, Fraction::new(3, 4), 1),
        Some(Fret::Number(7))
    );
    assert_eq!(fret_at(&open, 3, Fraction::ZERO, 5), Some(Fret::Number(5)));

    // 8. The user edits the same bar; undo conflicts and changes nothing.
    user_press(&mut open, 2, Fraction::new(3, 4), 1, 9);
    assert_eq!(open.document().revision(), 6);
    let before = open.document().song().clone();
    for revision in [json!(2), Value::Null] {
        let mut args = json!({"document": "d2", "expected_revision": 6});
        if !revision.is_null() {
            args["revision"] = revision;
        }
        let reply = call(&mut open, "undo", args);
        assert!(reply.is_error);
        assert_eq!(reply.result["code"], "conflict");
        assert_eq!(reply.result["target"], 2);
        assert_eq!(
            reply.result["later"],
            json!({"revision": 6, "author": "user", "label": "Write fret 9"})
        );
        assert_eq!(
            reply.result["hint"],
            "The later step stays; leave this edit or change it with a new edit."
        );
        assert_eq!(reply.result["revision"], 6);
        assert_eq!(open.document().revision(), 6);
        assert_eq!(open.document().song(), &before);
    }

    // 9. History, newest first.
    let reply = call(&mut open, "get_history", json!({"limit": 6}));
    assert!(!reply.is_error, "{:?}", reply.result);
    let history = reply.result["history"].as_array().unwrap();
    assert_eq!(
        history
            .iter()
            .map(|entry| entry["revision"].as_u64().unwrap())
            .collect::<Vec<_>>(),
        vec![6, 5, 4, 3, 2, 1]
    );
    assert_eq!(
        history
            .iter()
            .map(|entry| entry["author"].as_str().unwrap())
            .collect::<Vec<_>>(),
        vec!["user", "agent", "agent", "user", "agent", "agent"]
    );
    assert_eq!(
        history
            .iter()
            .map(|entry| entry["kind"].as_str().unwrap())
            .collect::<Vec<_>>(),
        vec!["edit", "redo", "undo", "edit", "edit", "edit"]
    );
    assert_eq!(
        history
            .iter()
            .map(|entry| entry["label"].as_str().unwrap())
            .collect::<Vec<_>>(),
        vec![
            "Write fret 9",
            "Redo write_beat",
            "Undo write_beat",
            "Write fret 5",
            "write_beat",
            "Solo bars 1-4"
        ]
    );
    assert_eq!(history[1]["of"], 2);
    assert_eq!(history[2]["of"], 2);
    for entry in [&history[0], &history[3], &history[4], &history[5]] {
        assert!(entry.get("of").is_none());
    }

    // 10. Unsaved changes block new_document; save and save_as work.
    let reply = call(
        &mut open,
        "new_document",
        json!({"document": "d2", "expected_revision": 6}),
    );
    assert!(reply.is_error);
    assert_eq!(reply.result["code"], "unsaved_changes");
    let reply = call(
        &mut open,
        "save",
        json!({"document": "d2", "expected_revision": 6}),
    );
    assert!(reply.is_error);
    assert_eq!(reply.result["code"], "no_path");
    assert_eq!(
        reply.result["hint"],
        "Use save_as with an absolute path ending in .tabslinger."
    );

    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let path =
        std::env::temp_dir().join(format!("tsm-release-{}-{n}.tabslinger", std::process::id()));
    let path_text = path.to_string_lossy().into_owned();
    let _ = fs::remove_file(&path);
    let reply = call(
        &mut open,
        "save_as",
        json!({"document": "d2", "expected_revision": 6, "path": path_text}),
    );
    assert!(!reply.is_error, "{:?}", reply.result);
    assert_eq!(reply.result["document"], "d2");
    assert_eq!(reply.result["path"], path_text);
    assert_eq!(reply.result["saved_revision"], 6);
    assert_eq!(reply.result["dirty"], false);
    assert!(!open.is_dirty());
    let saved = fs::read_to_string(&path).unwrap();
    let decoded = decode_song(&saved).unwrap();
    assert_eq!(&decoded, open.document().song());
    assert_eq!(fret_at(&open, 3, Fraction::ZERO, 5), Some(Fret::Number(5)));
    assert_eq!(
        fret_at(&open, 1, Fraction::new(3, 4), 1),
        Some(Fret::Number(9))
    );
    let _ = fs::remove_file(&path);

    // 11. With agent edits disabled only read tools work.
    let arguments = json!({
        "document": "d2",
        "expected_revision": 6,
        "bar": 1,
        "pos": "0",
        "length": "1/4",
        "notes": [{"string": 1, "fret": 0}]
    })
    .as_object()
    .unwrap()
    .clone();
    let reply = call_tool(&mut open, false, "write_beat", arguments);
    assert!(reply.is_error);
    assert_eq!(reply.result["code"], "agent_edits_disabled");
    let reply = call_tool(&mut open, false, "get_bars", serde_json::Map::new());
    assert!(!reply.is_error, "{:?}", reply.result);
    assert_eq!(reply.result["document"], "d2");
}
