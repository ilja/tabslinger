//! The notes-and-techniques release test: the agent writes a 16-bar solo in Drop D, fixes a
//! mistake, undoes and redoes the fix and saves, while the user marks another bar.

use std::fs;

use serde_json::{Value, json};
use tabslinger_core::{
    Cursor, EditorKey, Fraction, OpenDocument, Toggle, bars_text, bars_view, decode_song,
    new_document_song,
};
use tabslinger_mcp::{ToolReply, call_tool};

struct Session(OpenDocument);

impl Session {
    fn call(&mut self, tool: &str, args: Value) -> ToolReply {
        let arguments = args.as_object().expect("object args").clone();
        call_tool(&mut self.0, true, tool, arguments)
    }

    /// A write with the open document and its current revision.
    fn write(&mut self, tool: &str, mut args: Value) -> ToolReply {
        let outline = self.call("get_outline", json!({})).result;
        args["document"] = outline["document"].clone();
        args["expected_revision"] = outline["revision"].clone();
        self.call(tool, args)
    }

    fn edit(&mut self, tool: &str, args: Value) -> Value {
        let reply = self.write(tool, args);
        assert!(!reply.is_error, "{tool}: {}", reply.result);
        reply.result
    }

    fn revision(&self) -> u64 {
        self.0.document().revision()
    }

    /// The get_bars lines of one bar after the bar and voice lines.
    fn bar(&self, bar: u32) -> Vec<String> {
        let view = bars_view(self.0.document().song(), 1, bar, Some(bar)).expect("a bar");
        bars_text(&view)
            .lines()
            .skip(3)
            .map(str::to_string)
            .collect()
    }

    fn warnings(&mut self) -> Value {
        self.call("validate", json!({})).result["fill_warnings"].clone()
    }

    /// The user palm mutes the note on `string` at the start of bar `bar`.
    fn user_mutes(&mut self, bar: usize, string: u8) {
        let session = self.0.session_mut();
        session.set_cursor(Cursor {
            track: 0,
            bar: bar - 1,
            voice: 0,
            pos: Fraction::ZERO,
            string,
        });
        session
            .press(EditorKey::Toggle(Toggle::PalmMute))
            .expect("the user's key edit succeeds");
    }
}

fn beat(bar: u32, pos: &str, length: &str, notes: &[(u8, u8)]) -> Value {
    let notes: Vec<Value> = notes
        .iter()
        .map(|&(string, fret)| json!({"string": string, "fret": fret}))
        .collect();
    json!({"tool": "write_beat", "bar": bar, "pos": pos, "length": length, "notes": notes})
}

fn triplet(pos: &str, fret: u8) -> Value {
    let mut step = beat(3, pos, "1/8", &[(2, fret)]);
    step["tuplet"] = "3:2".into();
    step
}

fn technique(bar: u32, pos: &str, string: u8, technique: Value) -> Value {
    json!({"tool": "set_technique", "bar": bar, "pos": pos, "string": string,
        "technique": technique})
}

/// Sixteen bars; bar 10 is left a quarter short.
fn solo() -> Vec<Value> {
    let mut steps = vec![
        // Bar 1: a Drop D power chord, a rest and two notes.
        beat(1, "0", "1/4", &[(6, 0), (5, 0), (4, 0)]),
        beat(1, "1/4", "1/4", &[]),
        beat(1, "1/2", "1/4", &[(3, 7)]),
        beat(1, "3/4", "1/4", &[(3, 9)]),
        // Bar 2: a hammer-on and a slide.
        beat(2, "0", "1/4", &[(3, 7)]),
        beat(2, "1/4", "1/4", &[(3, 9)]),
        beat(2, "1/2", "1/4", &[(2, 8)]),
        beat(2, "3/4", "1/4", &[(2, 10)]),
        // Bar 3: a triplet.
        beat(3, "0", "1/4", &[(2, 8)]),
        triplet("1/4", 8),
        triplet("1/3", 10),
        triplet("5/12", 8),
        beat(3, "1/2", "1/2", &[(3, 9)]),
        // Bars 4 and 5: a note tied over the barline.
        beat(4, "0", "1/2", &[(2, 8)]),
        beat(4, "1/2", "1/4", &[(2, 10)]),
        beat(4, "3/4", "1/2", &[(1, 7)]),
        beat(5, "1/4", "1/4", &[]),
        beat(5, "1/2", "1/2", &[(2, 8)]),
    ];
    for bar in 6..=15 {
        let quarters = if bar == 10 { 3 } else { 4 };
        for quarter in 0..quarters {
            let pos = ["0", "1/4", "1/2", "3/4"][quarter];
            steps.push(beat(bar, pos, "1/4", &[(3, 7 + quarter as u8)]));
        }
    }
    steps.push(beat(16, "0", "1", &[(5, 7), (4, 9), (3, 9)]));
    steps.extend([
        technique(2, "0", 3, json!({"type": "legato"})),
        technique(2, "1/2", 2, json!({"type": "slide_out", "slide": "legato"})),
        technique(
            6,
            "1/2",
            3,
            json!({"type": "bend", "points": [
                {"time": 0, "quarter_tones": 0},
                {"time": 4, "quarter_tones": 4},
                {"time": 12, "quarter_tones": 4}
            ]}),
        ),
        technique(7, "3/4", 3, json!({"type": "vibrato", "width": "wide"})),
        json!({"tool": "set_mark", "bar": 16, "pos": "0", "mark": {"type": "fermata"}}),
    ]);
    steps
}

#[test]
fn agent_writes_a_solo_with_techniques_fixes_it_and_saves_beside_the_user() {
    let mut session = Session(OpenDocument::new(new_document_song()));

    // 1. A new document in Drop D with sixteen bars.
    session.edit("new_document", json!({}));
    session.edit("set_track", json!({"tuning": "drop_d"}));
    session.edit("insert_bars", json!({"bar": 5, "count": 12}));

    // 2. The solo in one batch.
    let reply = session.edit("batch", json!({"label": "Solo", "steps": solo()}));
    assert_eq!(reply["changed"], true);
    assert_eq!(
        reply["warnings"],
        json!([{"track": 1, "bar": 10, "voice": 1, "code": "bar_short", "delta": "-1/4"}])
    );
    assert_eq!(
        session.bar(2)[0],
        "pos 0 length 1/4 notes 3:7{legato}",
        "hammer-on"
    );
    assert_eq!(
        session.bar(2)[2],
        "pos 1/2 length 1/4 notes 2:8{slide legato}"
    );
    assert_eq!(
        session.bar(3)[2],
        "pos 1/3 length 1/8 tuplet 3:2 notes 2:10"
    );
    assert_eq!(session.bar(4)[2], "pos 3/4 length 1/4 notes 1:7");
    assert_eq!(session.bar(5)[0], "pos 0 length 1/4 notes 1:7~");
    assert_eq!(
        session.bar(6)[2],
        "pos 1/2 length 1/4 notes 3:9{bend 0@0 4@4 4@12}"
    );
    assert_eq!(
        session.bar(16)[0],
        "pos 0 length 1 notes 3:9 4:9 5:7 beat{fermata}"
    );

    // 3. Validate, then fix the short bar and slur into the new note.
    assert_eq!(session.warnings()[0]["bar"], 10);
    session.edit(
        "batch",
        json!({"label": "Fix bar 10", "steps": [
            beat(10, "3/4", "1/4", &[(3, 12)]),
            technique(10, "1/2", 3, json!({"type": "legato"}))
        ]}),
    );
    let fix = session.revision();
    assert_eq!(session.warnings(), json!([]));
    let fixed = session.bar(10);
    assert_eq!(fixed[2], "pos 1/2 length 1/4 notes 3:9{legato}");

    // 4. The user marks another bar; a stale revision changes nothing.
    session.user_mutes(12, 3);
    let marked = session.bar(12);
    assert_eq!(marked[0], "pos 0 length 1/4 notes 3:7{pm}");
    let before = session.0.document().song().clone();
    let outline = session.call("get_outline", json!({})).result;
    let reply = session.call(
        "undo",
        json!({"document": outline["document"], "expected_revision": fix, "revision": fix}),
    );
    assert_eq!(reply.result["code"], "stale_revision");
    assert_eq!(session.0.document().song(), &before);

    // 5. Undo and redo the fix; the user's mark stays.
    session.edit("undo", json!({"revision": fix}));
    assert_eq!(session.bar(10)[2], "pos 1/2 length 1/4 notes 3:9");
    assert_eq!(session.warnings()[0]["bar"], 10);
    assert_eq!(session.bar(12), marked);
    session.edit("redo", json!({"revision": fix}));
    assert_eq!(session.bar(10), fixed);
    assert_eq!(session.bar(12), marked);

    // 6. After the user touches the fixed bar, undoing the fix conflicts.
    session.user_mutes(10, 3);
    let before = session.0.document().song().clone();
    let reply = session.write("undo", json!({"revision": fix}));
    assert_eq!(reply.result["code"], "conflict");
    assert_eq!(session.0.document().song(), &before);

    // 7. Save and read it back.
    let path = std::env::temp_dir().join(format!(
        "tsm-release-techniques-{}.tabslinger",
        std::process::id()
    ));
    let _ = fs::remove_file(&path);
    session.edit("save_as", json!({"path": path.to_string_lossy()}));
    let saved = fs::read_to_string(&path).expect("the saved file");
    assert_eq!(
        decode_song(&saved).as_ref(),
        Ok(session.0.document().song())
    );
    let _ = fs::remove_file(&path);
}
