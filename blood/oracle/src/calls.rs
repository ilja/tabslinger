//! Tool calls on an open document, right and wrong ones, with the whole reply.

use std::path::Path;
use std::{fs, io};

use serde_json::{Map, Value, json};
use tabslinger_core::{EditorKey, OpenDocument, encode_song, sample_song, technique_song};
use tabslinger_mcp::{Effect, HostRequest, TOOLS, ToolKind, call_tool};

use crate::commands::{broken, command, templates, touched_text};
use crate::random::Random;
use crate::song_text::hash;
use crate::writer::Golden;

const SESSIONS: u64 = 90;
const CALLS: usize = 24;
/// Sessions with files and a user at the keys.
const SHARED_SESSIONS: u64 = 90;
const SHARED_STEPS: usize = 30;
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

/// Whether edits are allowed, the tool and its arguments.
fn call(random: &mut Random, open: &OpenDocument) -> (bool, String, Value) {
    if random.chance(28) {
        let (tool, arguments) = read(random, open);
        return (random.chance(80), tool.into(), Value::Object(arguments));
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
    let document = if random.chance(3) {
        "d7".into()
    } else {
        open.id().to_string()
    };
    arguments.insert("document".into(), json!(document));
    if random.chance(3) {
        arguments.remove(random.pick(&["document", "expected_revision"]));
    }
    (random.chance(97), tool, Value::Object(arguments))
}

fn session(index: u64) -> String {
    let mut random = Random(1000 + index);
    let song = if index.is_multiple_of(2) {
        sample_song()
    } else {
        technique_song()
    };
    let mut open = OpenDocument::new(song);
    let calls: Vec<String> = (0..CALLS)
        .map(|_| {
            let (allowed, tool, arguments) = call(&mut random, &open);
            call_line(&mut open, allowed, &tool, arguments)
        })
        .collect();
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

/// "<keys>\t<reply>" of get_cursor after the keys.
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
            let words: Vec<String> = keys.iter().map(|key| format!("{key:?}")).collect();
            let reply = call_tool(&mut open, true, "get_cursor", Map::new());
            format!("{}\t{}", words.join(" "), reply.result)
        })
        .collect()
}

/// The keys a user presses beside the agent: mostly frets, whose second digit joins the first
/// while nothing came between.
fn user_key(random: &mut Random) -> EditorKey {
    let keys = [
        EditorKey::Digit(1),
        EditorKey::Digit(1),
        EditorKey::Digit(2),
        EditorKey::Digit(2),
        EditorKey::Digit(0),
        EditorKey::Digit(5),
        EditorKey::Left,
        EditorKey::Right,
        EditorKey::Right,
        EditorKey::Up,
        EditorKey::Down,
        EditorKey::Dot,
        EditorKey::Rest,
        EditorKey::Delete,
        EditorKey::Undo,
        EditorKey::Redo,
        EditorKey::ExtendRight,
        EditorKey::SelectAll,
        EditorKey::InsertBarBefore,
        EditorKey::DeleteBar,
    ];
    keys[random.below(keys.len())]
}

/// Where the golden sessions have their files; the oracle uses a directory of its own.
const SONGS: &str = "/songs";
/// Before the words of serde.
const NO_JSON: &str = "The file is not a TabSlinger document: ";

/// Runs one step of a session: "<what>\t...\t<state>".
struct SharedSession<'a> {
    open: OpenDocument,
    directory: &'a str,
    lines: Vec<String>,
}

impl SharedSession<'_> {
    /// Adds `line` with the document after it.
    fn note(&mut self, line: &str) {
        let session = self.open.session();
        let cursor = session.cursor();
        let selection = session.selection().map_or("-".into(), |selection| {
            let (from, to) = selection.range();
            format!("{} {} {} {}", from.bar, from.pos, to.bar, to.pos)
        });
        let path = self
            .open
            .path()
            .map_or("-".into(), |path| path.display().to_string());
        let state = format!(
            "{} {} {} {} {}|{selection}|{} {} {path}",
            cursor.track,
            cursor.bar,
            cursor.voice,
            cursor.pos,
            cursor.string,
            self.open.id(),
            self.open.is_dirty(),
        );
        self.lines
            .push(format!("{line}\t{state}").replace(self.directory, SONGS));
    }

    fn press(&mut self, key: EditorKey) {
        let done = match self.open.session_mut().press(key) {
            Ok(_) => "ok".into(),
            Err(error) => error.to_string(),
        };
        self.note(&format!("key\t{key:?}\t{done}"));
    }

    /// Calls `tool` with the guard of the open document.
    fn call(&mut self, tool: &str, mut arguments: Value) {
        arguments["document"] = json!(self.open.id().to_string());
        arguments["expected_revision"] = json!(self.open.document().revision());
        self.call_with(true, tool, arguments);
    }

    fn call_with(&mut self, allowed: bool, tool: &str, arguments: Value) {
        let text = arguments.to_string();
        let arguments = arguments.as_object().expect("an object").clone();
        let reply = call_tool(&mut self.open, allowed, tool, arguments);
        let effect = effect_text(&reply.effect);
        // The hash is that of the text with the paths of the goldens.
        let mut result = reply.result.to_string().replace(self.directory, SONGS);
        // The port has words of its own for what is wrong with JSON.
        if let Some((start, rest)) = result.split_once(NO_JSON) {
            let end = rest.find("\",\"ok\"").expect("a message");
            result = format!("{start}{NO_JSON}~{}", &rest[end..]);
        }
        if result.len() > MAX_REPLY {
            result = format!("#{}", hash(&[result]));
        }
        self.note(&format!(
            "{allowed}\t{tool}\t{text}\t{}\t{effect}\t{result}",
            reply.is_error
        ));
    }

    fn file_call(&mut self, random: &mut Random) {
        let names = [
            "a.tabslinger",
            "a.tabslinger",
            "b.tabslinger",
            "old.tabslinger",
            "old.tabslinger",
            "notes.tabslinger",
            "newer.tabslinger",
            "half.tabslinger",
            "bytes.tabslinger",
            "folder.tabslinger",
            "none/a.tabslinger",
            "old.tabslinger/a.tabslinger",
            "a.txt",
        ];
        let mut path = format!("{}/{}", self.directory, random.pick(&names));
        if random.chance(4) {
            path = "a.tabslinger".into();
        }
        match random.below(10) {
            0 => self.call("new_document", json!({})),
            1..=3 => self.call("open", json!({"path": path})),
            4 | 5 => self.call("save", json!({})),
            _ => {
                let overwrite = random.chance(60);
                self.call("save_as", json!({"path": path, "overwrite": overwrite}));
            }
        }
    }

    /// The agent calls something in the middle of a fret that the user types.
    fn call_between_digits(&mut self, random: &mut Random) {
        self.press(EditorKey::Digit(1));
        let tempo = json!({"tool": "set_tempo", "bpm": 60 + random.below(90)});
        let refused = json!({"tool": "delete_beat", "bar": 99, "pos": "0"});
        match random.below(8) {
            0 => self.call("batch", json!({"steps": [tempo, refused]})),
            1 => self.call("batch", json!({"steps": [tempo], "dry_run": true})),
            2 => self.call("batch", json!({"steps": [{"tool": "delete_time", "bar": 1, "pos": "0", "length": "1/8"}], "require_complete": true})),
            3 => self.call("batch", json!({"steps": []})),
            4 => self.call("delete_beat", json!({"bar": 99, "pos": "0"})),
            5 => self.call("redo", json!({"revision": 999})),
            6 => self.call_with(false, "undo", json!({})),
            _ => self.call("get_cursor", json!({})),
        }
        self.press(EditorKey::Digit(2));
    }

    fn step(&mut self, random: &mut Random) {
        match random.below(100) {
            0..=34 => self.press(user_key(random)),
            35..=46 => self.call_between_digits(random),
            47..=69 => self.file_call(random),
            _ => {
                let (allowed, tool, arguments) = call(random, &self.open);
                self.call_with(allowed, &tool, arguments);
            }
        }
    }
}

/// The names in `directory` in order, each with the hash of what is in it.
fn files_text(directory: &Path) -> io::Result<String> {
    let mut files = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let content = match fs::read_to_string(entry.path()) {
            Ok(text) => hash(&[text]),
            Err(_) => "-".into(),
        };
        files.push(format!("{name} {content}"));
    }
    files.sort();
    Ok(files.join("|"))
}

/// A session of an agent and a user on songs in files: a line for each step, then one for the
/// files and the song at the end.
fn shared_session(index: u64) -> io::Result<String> {
    let mut random = Random(5000 + index);
    let directory =
        std::env::temp_dir().join(format!("oracle-songs-{}-{index}", std::process::id()));
    fs::create_dir_all(directory.join("folder.tabslinger"))?;
    fs::write(
        directory.join("old.tabslinger"),
        encode_song(&technique_song()),
    )?;
    fs::write(directory.join("notes.tabslinger"), "hello")?;
    fs::write(directory.join("newer.tabslinger"), "{\"format_version\":9}")?;
    fs::write(
        directory.join("half.tabslinger"),
        "{\"format_version\":1,\"song\":{",
    )?;
    fs::write(directory.join("bytes.tabslinger"), [0xff, 0xfe])?;

    let mut session = SharedSession {
        open: OpenDocument::new(sample_song()),
        directory: directory.to_str().expect("a path that is text"),
        lines: Vec::new(),
    };
    for _ in 0..SHARED_STEPS {
        session.step(&mut random);
    }
    let song = hash(&[encode_song(session.open.document().song())]);
    let end = format!("end\t{}\t{song}", files_text(&directory)?);
    session.lines.push(end);
    fs::remove_dir_all(&directory)?;
    Ok(session.lines.join("\n"))
}

pub fn write() -> io::Result<()> {
    let sessions: Vec<String> = (0..SESSIONS).map(session).collect();
    let mut golden = Golden::new("mcp", "Tool calls and their replies.");
    golden.strings("GOLDEN_CALLS", &sessions);
    golden.strings("GOLDEN_WRONG_ARGUMENTS", &wrong_arguments());
    golden.strings("GOLDEN_CURSORS", &cursors());
    golden.save("mcp/golden/call_golden_tests.blood")?;

    let shared: Vec<String> = (0..SHARED_SESSIONS)
        .map(shared_session)
        .collect::<io::Result<_>>()?;
    let mut golden = Golden::new("mcp", "Sessions of an agent and a user on songs in files.");
    golden.strings("GOLDEN_SHARED_SESSIONS", &shared);
    golden.save("mcp/golden/shared_golden_tests.blood")
}
