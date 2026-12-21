//! The release test of the MCP design: an agent writes, checks, fixes, undoes and saves a song
//! through `tabslinger mcp` and the app's socket, while a user edits the same window by keys.
#![cfg(unix)]

mod common;
#[path = "common/solo.rs"]
mod solo;

use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use common::{Bridge, socket_path};
use rune::{App, AppSpec, Env, Key, Runtime};
use serde_json::{Value, json};
use solo::expected_song;
use tabslinger::{APP_REPLY_TIMEOUT, AppState, agent_handler, app_spec};
use tabslinger_mcp::SocketServer;

const BARS: u32 = 16;
/// The bar whose second half the agent forgets and then writes.
const FIX_BAR: u32 = 10;
/// The bar the user edits while the agent works elsewhere.
const USER_BAR: u32 = 2;

/// The headless app, the bridge to it and the agent's view of the document.
struct Session {
    app: Runtime<AppState>,
    /// The bridge, on its own thread so that the app can run frames while a call waits.
    calls: mpsc::Sender<(String, Value)>,
    replies: mpsc::Receiver<Value>,
    bridge: thread::JoinHandle<()>,
    server: SocketServer,
    document: String,
    revision: u64,
}

impl Session {
    fn start() -> Self {
        let spec = AppSpec {
            init: AppState::blank,
            ..app_spec()
        };
        let app = App::new(spec);
        let handle = app.handle();
        let mut runtime = app.headless_runtime((1440.0, 900.0), Env::new(false, 1.0));
        runtime.frame(0.0);
        let path = socket_path();
        let server = tabslinger_mcp::serve(&path, agent_handler(handle, APP_REPLY_TIMEOUT))
            .expect("serve the app");
        let (calls, requests) = mpsc::channel::<(String, Value)>();
        let (answers, replies) = mpsc::channel();
        let bridge = thread::spawn(move || {
            let mut bridge = Bridge::spawn(&path);
            bridge.initialize();
            for (id, (tool, arguments)) in (2..).zip(requests) {
                let params = json!({"name": tool, "arguments": arguments});
                let reply = bridge.request(id, "tools/call", params);
                answers.send(reply).expect("the test waits");
            }
            bridge.close();
        });
        Self {
            app: runtime,
            calls,
            replies,
            bridge,
            server,
            document: String::new(),
            revision: 0,
        }
    }

    /// Call a tool as the agent does, running the app until the reply is there.
    fn call(&mut self, tool: &str, arguments: Value) -> Value {
        self.calls
            .send((tool.to_string(), arguments))
            .expect("the bridge runs");
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            self.app.frame(1.0 / 60.0);
            match self.replies.recv_timeout(Duration::from_millis(1)) {
                Ok(reply) => return reply["result"]["structuredContent"].clone(),
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    assert!(Instant::now() < deadline, "no reply to {tool}");
                }
                Err(error) => panic!("the bridge stopped during {tool}: {error}"),
            }
        }
    }

    /// A call that must succeed. Remembers the document and revision it returns.
    fn ok(&mut self, tool: &str, arguments: Value) -> Value {
        let reply = self.call(tool, arguments);
        assert_eq!(reply["ok"], true, "{tool}: {reply}");
        self.remember(&reply);
        reply
    }

    fn remember(&mut self, reply: &Value) {
        self.document = reply["document"].as_str().expect("a document").into();
        self.revision = reply["revision"].as_u64().expect("a revision");
    }

    /// `arguments` with the document and revision the agent last saw.
    fn guarded(&self, mut arguments: Value) -> Value {
        arguments["document"] = json!(self.document);
        arguments["expected_revision"] = json!(self.revision);
        arguments
    }

    /// A single call of `tool`; a batch step given as `arguments` loses its tool name.
    fn edit(&mut self, tool: &str, mut arguments: Value) -> Value {
        arguments
            .as_object_mut()
            .expect("object arguments")
            .remove("tool");
        let arguments = self.guarded(arguments);
        self.ok(tool, arguments)
    }

    /// Everything a read shows of the song and its history.
    fn snapshot(&mut self) -> (Value, Value) {
        let bars = self.call("get_bars", json!({"format": "json"}));
        let history = self.call("get_history", json!({"limit": 500}));
        (bars, history)
    }

    fn bar(&mut self, bar: u32) -> String {
        let reply = self.call("get_bars", json!({"first_bar": bar, "last_bar": bar}));
        reply["text"].as_str().expect("bar text").to_string()
    }

    fn key(&mut self, key: Key) {
        self.app.key(key.into());
        self.app.frame(1.0 / 60.0);
    }

    /// The user walks the cursor to the first beat of `bar` and types a fret there.
    fn user_types(&mut self, bar: u32, fret: &str) {
        for _ in 0..500 {
            let cursor = self.call("get_cursor", json!({}))["cursor"].clone();
            let at = cursor["bar"].as_u64().expect("a bar");
            if at == u64::from(bar) && cursor["pos"] == "0" {
                self.key(Key::Text(fret.into()));
                return;
            }
            let ahead = at < u64::from(bar);
            self.key(if ahead { Key::Right } else { Key::Left });
        }
        panic!("the cursor never reached bar {bar}");
    }

    fn close(self) {
        drop(self.calls);
        self.bridge.join().expect("the bridge closes");
        drop(self.server);
    }
}

fn beat(bar: u32, pos: &str, length: &str, notes: &[(u8, u8)]) -> Value {
    let notes: Vec<Value> = notes
        .iter()
        .map(|&(string, fret)| json!({"string": string, "fret": fret}))
        .collect();
    json!({"tool": "write_beat", "bar": bar, "pos": pos, "length": length, "notes": notes})
}

fn technique(bar: u32, pos: &str, string: u8, technique: Value) -> Value {
    json!({"tool": "set_technique", "bar": bar, "pos": pos, "string": string, "technique": technique})
}

/// The 16 bars, with the second half of bar 10 forgotten.
fn solo_steps() -> Vec<Value> {
    let mut steps = vec![json!({"tool": "insert_bars", "bar": 5, "count": BARS - 4})];
    // Chords and rests.
    steps.push(beat(1, "0", "1/2", &[(6, 0), (5, 0), (4, 0)]));
    steps.push(beat(1, "1/2", "1/4", &[]));
    steps.push(beat(1, "3/4", "1/4", &[(3, 7)]));
    // A bend and a slide.
    steps.push(beat(2, "0", "1/2", &[(3, 9)]));
    steps.push(beat(2, "1/2", "1/4", &[(3, 7)]));
    steps.push(beat(2, "3/4", "1/4", &[(3, 9)]));
    steps.push(technique(
        2,
        "0",
        3,
        json!({"type": "bend", "points": [
            {"time": 0, "quarter_tones": 0},
            {"time": 6, "quarter_tones": 4},
            {"time": 12, "quarter_tones": 4},
        ]}),
    ));
    steps.push(technique(
        2,
        "1/2",
        3,
        json!({"type": "slide_out", "slide": "shift"}),
    ));
    // A hammer-on.
    steps.push(beat(3, "0", "1/4", &[(2, 5)]));
    steps.push(beat(3, "1/4", "1/4", &[(2, 8)]));
    steps.push(technique(3, "0", 2, json!({"type": "legato"})));
    // A triplet, then a half note that ties into the next bar.
    for (pos, fret) in [("1/2", 7), ("7/12", 9), ("2/3", 7)] {
        let mut step = beat(3, pos, "1/8", &[(3, fret)]);
        step["tuplet"] = json!("3:2");
        steps.push(step);
    }
    steps.push(beat(3, "3/4", "1/2", &[(2, 8)]));
    steps.push(beat(4, "1/4", "1/2", &[(1, 5)]));
    steps.push(beat(4, "3/4", "1/4", &[]));
    for bar in 5..=BARS {
        steps.push(beat(bar, "0", "1/2", &[(4, 7)]));
        if bar != FIX_BAR {
            steps.push(beat(bar, "1/2", "1/2", &[(4, 5)]));
        }
    }
    steps.push(json!({
        "tool": "set_mark", "bar": BARS, "pos": "1/2", "mark": {"type": "fermata"}
    }));
    steps
}

fn warned_bars(validation: &Value) -> Vec<u64> {
    let warnings = validation["fill_warnings"].as_array().expect("warnings");
    warnings
        .iter()
        .filter_map(|warning| warning["bar"].as_u64())
        .collect()
}

#[test]
fn an_agent_writes_fixes_undoes_and_saves_while_a_user_edits() {
    let mut session = Session::start();

    // 1. A new document, its track in Drop D.
    let outline = session.ok("get_outline", json!({}));
    assert_eq!(outline["bar_count"], 4);
    session.edit("new_document", json!({}));
    session.edit("set_track", json!({"tuning": "drop_d"}));
    let outline = session.ok("get_outline", json!({}));
    assert_eq!(outline["tracks"][0]["tuning_preset"], "Drop D");

    // 2. The solo.
    let written = session.edit("batch", json!({"label": "Solo", "steps": solo_steps()}));
    assert_eq!(session.ok("get_outline", json!({}))["bar_count"], BARS);
    for (bar, mark) in [
        (1, "rest"),
        (1, "notes 4:0 5:0 6:0"),
        (2, "bend"),
        (2, "slide shift"),
        (3, "legato"),
        (3, "3:2"),
        (4, "2:8~"),
        (BARS, "fermata"),
    ] {
        let text = session.bar(bar);
        assert!(text.contains(mark), "bar {bar} lacks {mark}: {text}");
    }
    assert!(written["revision"].as_u64().is_some());

    // 3. Validate and fix the short bar.
    let validation = session.ok("validate", json!({}));
    assert_eq!(warned_bars(&validation), [u64::from(FIX_BAR)]);
    let short = session.bar(FIX_BAR);
    let fixed = session.edit("write_beat", beat(FIX_BAR, "1/2", "1/2", &[(4, 5)]));
    let fix = fixed["revision"].as_u64().expect("the fix's revision");
    assert!(warned_bars(&session.ok("validate", json!({}))).is_empty());
    let whole = session.bar(FIX_BAR);

    // The user edits another bar.
    session.user_types(USER_BAR, "3");
    let user_bar = session.bar(USER_BAR);

    // A stale revision changes nothing.
    let before = session.snapshot();
    let stale = session.guarded(json!({"revision": fix}));
    let reply = session.call("undo", stale);
    assert_eq!(reply["code"], "stale_revision", "{reply}");
    assert_eq!(session.snapshot(), before);

    // 4. Undo and redo the fix; the user's edit stays.
    session.ok("get_outline", json!({}));
    session.edit("undo", json!({"revision": fix}));
    assert_eq!(session.bar(FIX_BAR), short);
    assert_eq!(session.bar(USER_BAR), user_bar);
    session.edit("redo", json!({"revision": fix}));
    assert_eq!(session.bar(FIX_BAR), whole);
    assert_eq!(session.bar(USER_BAR), user_bar);

    // The user edits the bar of the fix: undo conflicts and changes nothing.
    session.user_types(FIX_BAR, "2");
    let shared = session.bar(FIX_BAR);
    assert_ne!(shared, whole);
    session.ok("get_outline", json!({}));
    let before = session.snapshot();
    let conflicting = session.guarded(json!({"revision": fix}));
    let reply = session.call("undo", conflicting);
    assert_eq!(reply["code"], "conflict", "{reply}");
    assert_eq!(session.snapshot(), before);

    // 5. Save.
    let folder = std::env::temp_dir().join(format!("tabslinger-release-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let file = folder.join("solo.tabslinger");
    session.edit("save_as", json!({"path": file, "overwrite": true}));
    assert_eq!(session.ok("get_outline", json!({}))["dirty"], false);
    let saved = tabslinger_mcp::read_document(&file).expect("the saved file");
    let song = tabslinger_core::decode_song(&saved).expect("a song");
    assert_eq!(song, expected_song());

    let _ = std::fs::remove_dir_all(folder);
    session.close();
}
