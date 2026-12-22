//! Tool calls on an open document, right and wrong ones, with the whole reply.

use std::io;

use serde_json::{Map, Value, json};
use tabslinger_core::{EditorKey, OpenDocument, sample_song, technique_song};
use tabslinger_mcp::{Effect, HostRequest, TOOLS, ToolKind, call_tool};

use crate::commands::{broken, command, templates, touched_text};
use crate::random::Random;
use crate::song_text::hash;
use crate::writer::Golden;

const SESSIONS: u64 = 90;
const CALLS: usize = 24;
/// Longer replies are compared by their hash.
const MAX_REPLY: usize = 700;

fn bars_text(from: usize, to: Option<usize>) -> String {
    format!("{from}..{}", to.map_or("-".into(), |to| to.to_string()))
}

fn effect_text(effect: &Effect) -> String {
    match effect {
        Effect::None => "-".into(),
        Effect::Edited(touched) => touched_text(touched),
        Effect::Replaced => "replaced".into(),
        Effect::Host(HostRequest::Stop) => "stop".into(),
        Effect::Host(HostRequest::Report) => "report".into(),
        Effect::Host(HostRequest::Play {
            from,
            to,
            looping,
            speed,
        }) => {
            format!(
                "play {} {} {}",
                bars_text(*from, *to),
                json!(looping),
                json!(speed)
            )
        }
        Effect::Host(HostRequest::Export {
            path,
            tracks,
            from,
            to,
        }) => {
            format!(
                "export {} {} {}",
                path.display(),
                bars_text(*from, *to),
                json!(tracks)
            )
        }
    }
}

/// "<edits allowed>\t<tool>\t<arguments>\t<error>\t<effect>\t<reply>".
fn call_line(open: &mut OpenDocument, allowed: bool, tool: &str, arguments: Value) -> String {
    let text = arguments.to_string();
    let Value::Object(arguments) = arguments else {
        panic!("{text}: arguments are an object");
    };
    let reply = call_tool(open, allowed, tool, arguments);
    let effect = effect_text(&reply.effect);
    let mut result = reply.result.to_string();
    if result.len() > MAX_REPLY {
        result = format!("#{}", hash(&[result]));
    }
    format!(
        "{allowed}\t{tool}\t{text}\t{}\t{effect}\t{result}",
        reply.is_error
    )
}

fn number_or(random: &mut Random, high: usize) -> Value {
    if random.chance(8) {
        json!(random.pick(&["x", "3", ""]))
    } else {
        json!(random.below(high))
    }
}

/// `arguments` with some of the members that `optional` makes.
fn some_of(random: &mut Random, optional: &[(&str, usize)]) -> Map<String, Value> {
    let mut arguments = Map::new();
    for &(name, high) in optional {
        if random.chance(45) {
            arguments.insert(name.into(), number_or(random, high));
        }
    }
    arguments
}

fn read(random: &mut Random, open: &OpenDocument) -> (&'static str, Map<String, Value>) {
    let bars = open.document().song().bars.len() + 2;
    let tracks = open.document().song().tracks.len() + 2;
    let (tool, mut arguments) = match random.below(12) {
        0 => ("get_outline", Map::new()),
        1..=4 => {
            let mut arguments = some_of(
                random,
                &[("track", tracks), ("first_bar", bars), ("last_bar", bars)],
            );
            if random.chance(50) {
                let format = random.pick(&["json", "json", "text", "xml"]);
                arguments.insert("format".into(), json!(format));
            }
            ("get_bars", arguments)
        }
        5 | 6 => (
            "validate",
            some_of(random, &[("first_bar", bars), ("last_bar", bars)]),
        ),
        7 | 8 => ("get_history", some_of(random, &[("limit", 6)])),
        9 => ("stop_playback", Map::new()),
        10 => ("get_playback", Map::new()),
        _ => {
            let mut arguments = some_of(
                random,
                &[("from_bar", bars), ("to_bar", bars), ("speed", 250)],
            );
            if random.chance(40) {
                arguments.insert("loop".into(), json!(random.chance(50)));
            }
            ("play", arguments)
        }
    };
    if random.chance(20) {
        arguments.insert(
            "document".into(),
            json!(random.pick(&["d1", "d1", "d2", ""])),
        );
    }
    if random.chance(4) {
        arguments.insert(random.pick(&["from", "bars", "tool"]).into(), json!(1));
    }
    (tool, arguments)
}

fn step(random: &mut Random, open: &OpenDocument) -> Value {
    if random.chance(20) {
        let (tool, mut arguments) = read(random, open);
        arguments.insert("tool".into(), json!(tool));
        return Value::Object(arguments);
    }
    let step = command(random, open.document().song());
    match random.below(40) {
        0 => broken(random, &step),
        1 => json!({"tool": random.pick(&["batch", "undo", "nope", "save"])}),
        2 => json!({"bar": 1}),
        3 => json!(random.below(3)),
        _ => step,
    }
}

fn batch(random: &mut Random, open: &OpenDocument) -> Map<String, Value> {
    let steps: Vec<Value> = (0..random.below(5)).map(|_| step(random, open)).collect();
    let mut arguments = Map::new();
    arguments.insert("steps".into(), json!(steps));
    if random.chance(25) {
        arguments.insert("dry_run".into(), json!(true));
    }
    if random.chance(15) {
        arguments.insert("require_complete".into(), json!(true));
    }
    if random.chance(30) {
        arguments.insert("label".into(), json!("Solo \"1\""));
    }
    arguments
}

/// A call that needs the guard, still without it.
fn write_call(random: &mut Random, open: &OpenDocument) -> (String, Map<String, Value>) {
    match random.below(20) {
        0..=5 => ("batch".into(), batch(random, open)),
        6..=8 => {
            let tool = random.pick(&["undo", "undo", "redo"]);
            let revision = usize::try_from(open.document().revision()).expect("few") + 2;
            let mut arguments = some_of(random, &[("revision", revision)]);
            if random.chance(40) {
                arguments.clear();
            }
            (tool.into(), arguments)
        }
        9 => {
            let bars = open.document().song().bars.len() + 2;
            let mut arguments = some_of(random, &[("from_bar", bars), ("to_bar", bars)]);
            let path = random.pick(&["/no/song.wav", "/no/song.WAV", "song.wav", "/no/song.mp3"]);
            arguments.insert("path".into(), json!(path));
            if random.chance(50) {
                let tracks: Vec<usize> = (0..random.below(4)).map(|_| random.below(4)).collect();
                arguments.insert("tracks".into(), json!(tracks));
            }
            ("export_audio".into(), arguments)
        }
        _ => {
            let mut command = command(random, open.document().song());
            if random.chance(12) {
                command = broken(random, &command);
            }
            let Value::Object(mut arguments) = command else {
                panic!("a command is an object");
            };
            let tool = arguments.remove("tool");
            let tool = tool.as_ref().and_then(Value::as_str).unwrap_or("nope");
            // A call is one line.
            (tool.replace('\n', " "), arguments)
        }
    }
}

fn call(random: &mut Random, open: &mut OpenDocument) -> String {
    if random.chance(28) {
        let (tool, arguments) = read(random, open);
        return call_line(open, random.chance(80), tool, Value::Object(arguments));
    }
    let (tool, mut arguments) = write_call(random, open);
    let revision = open.document().revision();
    let given = match random.below(30) {
        0 => json!(revision + 1),
        1 | 2 => json!(revision.saturating_sub(2)),
        3 => json!("1"),
        _ => json!(revision),
    };
    arguments.insert("expected_revision".into(), given);
    let document = if random.chance(3) { "d7" } else { "d1" };
    arguments.insert("document".into(), json!(document));
    if random.chance(3) {
        arguments.remove(random.pick(&["document", "expected_revision"]));
    }
    call_line(open, random.chance(97), &tool, Value::Object(arguments))
}

fn session(index: u64) -> String {
    let mut random = Random(1000 + index);
    let song = if index.is_multiple_of(2) {
        sample_song()
    } else {
        technique_song()
    };
    let mut open = OpenDocument::new(song);
    let calls: Vec<String> = (0..CALLS).map(|_| call(&mut random, &mut open)).collect();
    calls.join("\n")
}

/// Calls of every tool with one or two members of its arguments wrong.
fn wrong_arguments() -> Vec<String> {
    let mut random = Random(77);
    let mut lines = Vec::new();
    let mut calls: Vec<Value> = templates();
    calls.extend([
        json!({"tool": "batch", "label": "x", "steps": [{"tool": "delete_beat", "bar": 1, "pos": "0"}], "dry_run": true, "require_complete": false}),
        json!({"tool": "undo", "revision": 3}),
        json!({"tool": "redo", "revision": 3}),
        json!({"tool": "get_bars", "track": 1, "first_bar": 2, "last_bar": 3, "format": "json"}),
        json!({"tool": "validate", "first_bar": 2, "last_bar": 3}),
        json!({"tool": "get_history", "limit": 3}),
        json!({"tool": "get_outline"}),
        json!({"tool": "play", "from_bar": 1, "to_bar": 2, "loop": true, "speed": 80}),
        json!({"tool": "export_audio", "path": "/no/x.wav", "overwrite": true, "tracks": [1], "from_bar": 1, "to_bar": 2}),
    ]);
    for template in &mut calls {
        let name = template["tool"].as_str().expect("a tool").to_string();
        let tool = TOOLS.iter().find(|tool| tool.name == name).expect("a tool");
        let fields = template.as_object_mut().expect("an object");
        fields.remove("tool");
        fields.insert("document".into(), json!("d1"));
        if tool.kind == ToolKind::Write {
            fields.insert("expected_revision".into(), json!(0));
        }
        for _ in 0..7 {
            let arguments = broken(&mut random, template);
            if arguments.is_object() {
                let mut open = OpenDocument::new(sample_song());
                lines.push(call_line(&mut open, true, &name, arguments));
            }
        }
    }
    lines
}

/// "<cursor>\t<selection>\t<reply>" of get_cursor after some keys.
fn cursors() -> Vec<String> {
    let presses: [&[EditorKey]; 6] = [
        &[],
        &[EditorKey::Right, EditorKey::Down, EditorKey::Down],
        &[EditorKey::ExtendRight],
        &[
            EditorKey::Right,
            EditorKey::ExtendLeft,
            EditorKey::ExtendLeft,
        ],
        &[EditorKey::SelectAll],
        &[EditorKey::Left, EditorKey::Up],
    ];
    presses
        .iter()
        .map(|keys| {
            let mut open = OpenDocument::new(sample_song());
            for key in *keys {
                let _ = open.session_mut().press(*key);
            }
            let cursor = open.session().cursor();
            let selection = open.session().selection().map(|selection| {
                let (from, to) = selection.range();
                format!("{} {} {} {}", from.bar, from.pos, to.bar, to.pos)
            });
            let reply = call_tool(&mut open, true, "get_cursor", Map::new());
            format!(
                "{} {} {} {} {}\t{}\t{}",
                cursor.track,
                cursor.bar,
                cursor.voice,
                cursor.pos,
                cursor.string,
                selection.unwrap_or_default(),
                reply.result
            )
        })
        .collect()
}

pub fn write() -> io::Result<()> {
    let sessions: Vec<String> = (0..SESSIONS).map(session).collect();
    let mut golden = Golden::new("mcp", "Tool calls and their replies.");
    golden.strings("GOLDEN_CALLS", &sessions);
    golden.strings("GOLDEN_WRONG_ARGUMENTS", &wrong_arguments());
    golden.strings("GOLDEN_CURSORS", &cursors());
    golden.save("mcp/golden/call_golden_tests.blood")
}
