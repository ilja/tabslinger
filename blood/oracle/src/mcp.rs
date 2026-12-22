//! Agent access: tool schemas, wire JSON, setup texts, and what the bridge answers.

use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::thread::{scope, sleep, spawn};
use std::time::{Duration, Instant};

use serde_json::Value;
use tabslinger_core::{OpenDocument, sample_song};
use tabslinger_mcp::{
    Effect, HostRequest, PlaybackReport, SetupChoice, TOOLS, ToolReply, call_tool, host_error,
    playback_reply, serve,
};

use crate::writer::Golden;

/// The argument that makes the oracle a bridge.
pub const BRIDGE: &str = "bridge";

const INITIALIZE: &str = r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}"#;
const INITIALIZED: &str = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;

const VERSION: &str = r#""io.modelcontextprotocol/protocolVersion""#;
const CAPABILITIES: &str = r#""io.modelcontextprotocol/clientCapabilities""#;
const CLIENT: &str = r#""io.modelcontextprotocol/clientInfo""#;

pub fn write() -> io::Result<()> {
    let mut golden = Golden::new("mcp", "What the Rust crate `tabslinger-mcp` gives.");

    let tools: Vec<String> = TOOLS
        .iter()
        .map(|tool| {
            let schema = serde_json::to_string(&*(tool.schema)()).expect("JSON");
            format!(
                "{}\t{:?}\t{}\t{schema}",
                tool.name, tool.kind, tool.description
            )
        })
        .collect();
    golden.strings("GOLDEN_TOOLS", &tools);

    let inputs = values();
    let outputs: Vec<String> = inputs
        .iter()
        .map(|text| serde_json::from_str::<Value>(text))
        .map(|value| value.map_or_else(|_| "error".into(), |value| value.to_string()))
        .collect();
    golden.strings("GOLDEN_VALUES", &inputs);
    golden.strings("GOLDEN_VALUE_TEXTS", &outputs);

    let setup: Vec<String> = PATHS
        .iter()
        .flat_map(|path| SetupChoice::ALL.map(|choice| choice.text(path)))
        .collect();
    golden.strings("GOLDEN_PATHS", &PATHS.map(String::from));
    golden.strings("GOLDEN_SETUP", &setup);

    let sessions = sessions();
    let replies = all_replies(&sessions)?;
    // The long instructions once, not in every handshake.
    let handshake: Value = serde_json::from_str(replies[0].lines().next().expect("a reply"))
        .expect("the reply to initialize");
    let instructions = handshake["result"]["instructions"].to_string();
    golden.strings("GOLDEN_INSTRUCTIONS", std::slice::from_ref(&instructions));
    let replies: Vec<String> = replies
        .iter()
        .map(|reply| reply.replace(&instructions, "0"))
        .collect();
    let scripts: Vec<String> = sessions.iter().map(|lines| lines.join("\n")).collect();
    golden.strings("GOLDEN_SESSIONS", &scripts);
    golden.strings("GOLDEN_REPLIES", &replies);

    golden.save("mcp/golden/mcp_golden_tests.blood")
}

const PATHS: [&str; 5] = [
    "/opt/tabslinger",
    "/Applications/TabSlinger.app/Contents/MacOS/tabslinger",
    "/Users/a b/My Apps/tabslinger",
    "/tmp/it's \"here\" $HOME `x` \\ ;&|*/tabslinger",
    "/tmp/é\nnew line/tabslinger",
];

/// JSON texts that serde_json may write another way than they were read, and broken ones.
fn values() -> Vec<String> {
    let mut texts: Vec<String> = [
        r#"{"b":1,"a":{"d":[1, 2 ,{"z":null,"y":true}],"c":"x"}}"#,
        r#"{"a":1,"b":2,"a":3}"#,
        r#"{"é":1,"z":2,"aa":3,"a":4,"":5,"A":6}"#,
        r#""\u0000\u0001\b\f\n\r\t\"\\\/\u007f\u00e9\ud83d\ude00é""#,
        r#""\ud800""#,
        r#""\udc00x""#,
        "\"\n\"",
        "[]",
        "{}",
        " [ ] ",
        "[1,]",
        r#"{"a":1,}"#,
        "01",
        "+1",
        "1.",
        ".5",
        "-",
        "NaN",
        "nul",
        "",
        "1 2",
        "[1e400]",
        "-1e400",
    ]
    .map(String::from)
    .to_vec();
    texts.extend(
        [
            "0",
            "-0",
            "0.0",
            "-0.0",
            "1",
            "-1",
            "1.0",
            "1.5",
            "1e2",
            "1E+2",
            "1e-2",
            "0.1",
            "100000.0",
            "1e15",
            "1e16",
            "1e17",
            "123456789012345680.0",
            "1.5e300",
            "1e-5",
            "1e-6",
            "1e-7",
            "0.00001234",
            "5e-324",
            "1.7976931348623157e308",
            "9223372036854775807",
            "9223372036854775808",
            "18446744073709551615",
            "18446744073709551616",
            "-9223372036854775808",
            "-9223372036854775809",
            "3.141592653589793",
            "0.30000000000000004",
            "1e0",
            "10e-1",
            "1e-400",
        ]
        .map(String::from),
    );
    texts.push("[".repeat(127) + &"]".repeat(127));
    texts.push("[".repeat(128) + &"]".repeat(128));
    texts
}

/// Scripts for the bridge, a line for each message.
fn sessions() -> Vec<Vec<String>> {
    let mut sessions: Vec<Vec<String>> = Vec::new();
    let mut alone = |line: String| sessions.push(vec![line]);

    for version in [
        "2024-11-05",
        "2025-03-26",
        "2025-06-18",
        "2025-11-25",
        "2026-07-28",
        "1.0",
        "",
    ] {
        alone(INITIALIZE.replace("2025-06-18", version));
    }
    let params =
        |rest: &str| format!(r#"{{"jsonrpc":"2.0","id":0,"method":"initialize","params":{rest}}}"#);
    alone(params("{}"));
    alone(params("null"));
    for rest in [
        r#""capabilities":{}"#,
        r#""clientInfo":{"name":"t","version":"1"}"#,
        r#""capabilities":{},"clientInfo":{"name":"t"}"#,
        r#""capabilities":{},"clientInfo":{"name":5,"version":"1"}"#,
        r#""capabilities":{},"clientInfo":{"name":"t","version":"1","title":5}"#,
        r#""capabilities":{},"clientInfo":{"name":"t","version":"1","title":null,"icons":[],"websiteUrl":"x"}"#,
        r#""capabilities":{},"clientInfo":{"name":"t","version":"1","icons":5}"#,
        r#""capabilities":{},"clientInfo":{"name":"t","version":"1","icons":[{"src":"x","theme":"dark","sizes":["any"]}]}"#,
        r#""capabilities":{},"clientInfo":{"name":"t","version":"1","icons":[{"src":"x","theme":"blue"}]}"#,
        r#""capabilities":{},"clientInfo":{"name":"t","version":"1"},"zz":1,"_meta":{"a":1}"#,
        r#""capabilities":{},"clientInfo":{"name":"t","version":"1"},"_meta":5"#,
        r#""capabilities":{},"clientInfo":{"name":"t","version":"1"},"_meta":null"#,
        r#""capabilities":{},"clientInfo":{"name":"t","version":"1"},"protocolVersion":"x""#,
    ] {
        alone(params(&format!(
            r#"{{"protocolVersion":"2025-06-18",{rest}}}"#
        )));
    }
    for capabilities in [
        "5",
        "null",
        "[]",
        r#"{"roots":5}"#,
        r#"{"roots":null}"#,
        r#"{"roots":{"listChanged":5}}"#,
        r#"{"roots":{"listChanged":true},"sampling":{},"elicitation":{},"experimental":{"x":{}},"zork":5}"#,
        r#"{"extensions":5}"#,
        r#"{"extensions":{"x":5}}"#,
        r#"{"extensions":{"x":{}}}"#,
        r#"{"experimental":5}"#,
        r#"{"elicitation":5}"#,
        r#"{"elicitation":{"form":{"schemaValidation":true},"url":{}}}"#,
        r#"{"elicitation":{"form":5}}"#,
        r#"{"sampling":5}"#,
        r#"{"sampling":{"tools":5}}"#,
        r#"{"sampling":{"tools":{},"context":{}}}"#,
        r#"{"tasks":5}"#,
    ] {
        alone(INITIALIZE.replace(
            r#""capabilities":{}"#,
            &format!(r#""capabilities":{capabilities}"#),
        ));
    }

    // Before a session.
    let meta = |version: &str| format!(r#""_meta":{{{VERSION}:{version},{CAPABILITIES}:{{}}}}"#);
    let new = meta(r#""2026-07-28""#);
    let request = |id: i32, method: &str, params: &str| {
        format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"{method}","params":{{{params}}}}}"#)
    };
    let bare =
        |id: i32, method: &str| format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"{method}"}}"#);
    sessions.push(vec![
        bare(1, "ping"),
        INITIALIZED.into(),
        bare(2, "tools/list"),
        bare(3, "foo"),
        "[]".into(),
        "nonsense".into(),
        request(4, "server/discover", &new),
        bare(5, "server/discover"),
        request(6, "ping", &new),
        INITIALIZE.into(),
        bare(7, "ping"),
        request(8, "server/discover", &new),
    ]);
    sessions.push(vec![
        r#"{"jsonrpc":"2.0","id":1,"result":{}}"#.into(),
        bare(2, "ping"),
    ]);
    sessions.push(vec![
        r#"{"jsonrpc":"2.0","id":1,"error":{"code":1,"message":"x"}}"#.into(),
        bare(2, "ping"),
    ]);
    // Without a handshake.
    sessions.push(vec![
        request(1, "tools/call", &format!(r#""name":"get_outline",{new}"#)),
        request(2, "ping", &new),
        request(3, "tools/call", r#""name":"get_outline""#),
        request(4, "server/discover", &new),
        bare(5, "ping"),
        request(6, "nope", &new),
        request(
            7,
            "subscriptions/listen",
            &format!(r#""notifications":{{}},{new}"#),
        ),
        request(8, "logging/setLevel", &format!(r#""level":"info",{new}"#)),
        bare(9, "nope"),
        request(10, "tools/call", &format!(r#""name":"zz",{new}"#)),
        request(
            11,
            "tools/call",
            &format!(r#""name":"zz",{}"#, meta(r#""2025-06-18""#)),
        ),
        request(12, "ping", &meta(r#""2025-06-18""#)),
        INITIALIZE.into(),
        bare(13, "ping"),
    ]);
    sessions.push(vec![
        request(1, "tools/call", &format!(r#""name":5,{new}"#)),
        request(2, "tools/call", r#""name":5"#),
    ]);
    for version in [r#""2025-06-18""#, r#""2030-01-01""#, "7"] {
        sessions.push(vec![
            request(1, "nope", &meta(version)),
            request(2, "server/discover", &meta(version)),
        ]);
    }
    for value in ["5", "null", r#"{"roots":5}"#] {
        let meta = format!(r#""_meta":{{{VERSION}:"2026-07-28",{CAPABILITIES}:{value}}}"#);
        sessions.push(vec![request(1, "nope", &meta)]);
    }
    sessions.push(vec![request(
        1,
        "nope",
        &format!(r#""_meta":{{{VERSION}:"2025-06-18"}}"#),
    )]);

    // In a session.
    let mut within = |line: String| {
        sessions.push(vec![INITIALIZE.into(), INITIALIZED.into(), line]);
    };
    for line in [
        "",
        "   ",
        "hello",
        "{",
        "[]",
        r#"[{"jsonrpc":"2.0","id":1,"method":"ping"}]"#,
        "5",
        "null",
        r#""x""#,
        "{}",
        r#"{"jsonrpc":"2.0"}"#,
        r#"{"id":1,"method":"ping"}"#,
        r#"{"jsonrpc":"1.0","id":1,"method":"ping"}"#,
        r#"{"jsonrpc":2.0,"id":1,"method":"ping"}"#,
        r#"{"jsonrpc":"2.0","id":1,"id":2,"method":"ping"}"#,
        r#"{"jsonrpc":"2.0","id":1,"method":"ping","method":"foo"}"#,
        r#"{"jsonrpc":"2.0","jsonrpc":"2.0","id":1,"method":"ping"}"#,
        r#"{"jsonrpc":"2.0","id":1,"method":5}"#,
        r#"{"jsonrpc":"2.0","id":1,"method":null}"#,
        r#"{"jsonrpc":"2.0","id":1,"method":"ping","params":null}"#,
        r#"{"jsonrpc":"2.0","id":1,"method":"ping","params":[]}"#,
        r#"{"jsonrpc":"2.0","id":1,"method":"ping","params":5}"#,
        r#"{"jsonrpc":"2.0","id":1,"method":"ping","params":{},"params":{}}"#,
        r#"{"jsonrpc":"2.0","id":1,"method":"foo","params":[1]}"#,
        r#"{"jsonrpc":"2.0","id":1,"method":"foo","params":"x"}"#,
        r#"{"jsonrpc":"2.0","id":1,"method":"foo","params":{"a":1,"a":2}}"#,
        r#"{"jsonrpc":"2.0","id":1,"method":"ping","extra":1,"extra":2}"#,
        r#"{"jsonrpc":"2.0","id":1,"method":"ping","result":{}}"#,
        r#"{"jsonrpc":"2.0","id":1,"method":"ping","error":null}"#,
        r#"{"jsonrpc":"2.0","id":1,"method":"ping"} x"#,
        "\u{feff}{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}",
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\r",
        r#"  {"jsonrpc":"2.0","id":1,"method":"ping"} "#,
        r#"{"jsonrpc":"2.0","id":1,"method":"p\u0069ng"}"#,
        r#"{"jsonrpc":"2.0","method":"foo"}"#,
        r#"{"jsonrpc":"2.0","method":"foo","params":5}"#,
        r#"{"jsonrpc":"2.0","method":"tools/list"}"#,
        r#"{"jsonrpc":"2.0","method":"tools/call"}"#,
        r#"{"jsonrpc":"2.0","method":"tools/call","params":5}"#,
        r#"{"jsonrpc":"2.0","method":"tools/call","params":{"_meta":5}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/cancelled"}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":1.5}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":7,"reason":"x"}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":5}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/zork","params":5}"#,
        r#"{"jsonrpc":"2.0","id":1,"method":"notifications/zork","params":5}"#,
        r#"{"jsonrpc":"2.0","id":1,"method":"notifications/zork"}"#,
        r#"{"method":"foo"}"#,
        r#"{"jsonrpc":"2.0","method":5}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/progress","params":{}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized","params":5}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized","params":null}"#,
        r#"{"jsonrpc":"2.0","id":1,"result":{}}"#,
        r#"{"jsonrpc":"2.0","id":1,"result":5}"#,
        r#"{"jsonrpc":"2.0","id":1,"result":null}"#,
        r#"{"jsonrpc":"2.0","id":null,"result":{}}"#,
        r#"{"jsonrpc":"2.0","id":1,"result":{},"error":{"code":1,"message":"m"}}"#,
        r#"{"jsonrpc":"2.0","result":{}}"#,
        r#"{"jsonrpc":"2.0","id":1}"#,
        r#"{"jsonrpc":"2.0","id":1,"error":{}}"#,
        r#"{"jsonrpc":"2.0","id":1,"error":5}"#,
        r#"{"jsonrpc":"2.0","id":1,"error":{"code":1,"message":"m"}}"#,
        r#"{"jsonrpc":"2.0","id":1,"error":{"code":1.5,"message":"m"}}"#,
        r#"{"jsonrpc":"2.0","id":1,"error":{"code":3000000000,"message":"m"}}"#,
        r#"{"jsonrpc":"2.0","error":{"code":1,"message":"m"}}"#,
        r#"{"jsonrpc":"2.0","id":null,"error":{"code":1,"message":"m"}}"#,
        INITIALIZE,
    ] {
        within(line.into());
    }
    for id in [
        "null",
        "1.5",
        "1.0",
        "1e2",
        "-0",
        "-7",
        "9223372036854775807",
        "9223372036854775808",
        "9007199254740992.0",
        "true",
        "[1]",
        "{}",
        r#""""#,
        r#""a\u00e9\n/\u007f\u0001""#,
        r#""\ud800""#,
    ] {
        within(format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"ping"}}"#));
    }
    for params in [
        "null",
        "[]",
        r#"["get_outline"]"#,
        "5",
        "{}",
        r#"{"name":5}"#,
        r#"{"name":-5}"#,
        r#"{"name":1.0}"#,
        r#"{"name":1.5}"#,
        r#"{"name":1e30}"#,
        r#"{"name":18446744073709551615}"#,
        r#"{"name":null}"#,
        r#"{"name":[1]}"#,
        r#"{"name":{"a":1}}"#,
        r#"{"name":true}"#,
        r#"{"name":"zz"}"#,
        r#"{"name":"zz\"\n"}"#,
        r#"{"name":""}"#,
        r#"{"name":"get_outline"}"#,
        r#"{"name":"get_outline","arguments":{"b":1,"a":2}}"#,
        r#"{"name":"get_outline","arguments":null}"#,
        r#"{"name":"get_outline","arguments":[]}"#,
        r#"{"name":"get_outline","arguments":5}"#,
        r#"{"name":"get_outline","arguments":"x\"y"}"#,
        r#"{"name":"get_outline","arguments":1.5}"#,
        r#"{"name":"get_outline","arguments":true}"#,
        r#"{"arguments":null}"#,
        r#"{"arguments":5}"#,
        r#"{"arguments":5,"name":6}"#,
        r#"{"name":6,"arguments":5}"#,
        r#"{"name":"get_outline","name":"x"}"#,
        r#"{"name":"get_outline","arguments":{},"arguments":{}}"#,
        r#"{"name":"get_outline","zork":1,"zork":2}"#,
        r#"{"name":"get_outline","arguments":{"a":1,"a":2}}"#,
        r#"{"name":"get_outline","inputResponses":null}"#,
        r#"{"name":"get_outline","inputResponses":5}"#,
        r#"{"name":"get_outline","inputResponses":{}}"#,
        r#"{"name":"get_outline","inputResponses":{"x":{}}}"#,
        r#"{"name":"get_outline","requestState":5}"#,
        r#"{"name":"get_outline","requestState":null}"#,
        r#"{"name":"get_outline","requestState":"x"}"#,
        r#"{"name":"get_outline","task":5}"#,
        r#"{"name":"get_outline","_meta":5}"#,
        r#"{"name":"get_outline","_meta":null}"#,
        r#"{"name":"get_outline","_meta":[]}"#,
        r#"{"name":"get_outline","_meta":{"progressToken":{}}}"#,
    ] {
        within(format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{params}}}"#
        ));
    }
    for meta in [
        format!(r#"{VERSION}:"2025-06-18""#),
        format!(r#"{VERSION}:"2026-07-28""#),
        format!(r#"{VERSION}:"2026-07-28",{CAPABILITIES}:{{}}"#),
        format!(r#"{VERSION}:"x""#),
        format!(r#"{VERSION}:5"#),
        format!(r#"{VERSION}:"2026-07-28",{CAPABILITIES}:5"#),
        format!(r#"{VERSION}:"2026-07-28",{CAPABILITIES}:{{}},{CLIENT}:5"#),
    ] {
        within(format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"zz","_meta":{{{meta}}}}}}}"#
        ));
    }
    for method in [
        "ping",
        "server/discover",
        "logging/setLevel",
        "nope",
        "initialize",
        "subscriptions/listen",
        "tools/call",
        "tasks/get",
        "prompts/list",
        "resources/read",
        "notifications/initialized",
    ] {
        within(bare(1, method));
        for version in ["2026-07-28", "2025-06-18", "zz"] {
            within(request(1, method, &meta(&format!("\"{version}\""))));
        }
    }
    within(request(
        1,
        "tools/call",
        &format!(r#""name":"get_outline",{new}"#),
    ));
    // A second handshake counts for the requests after it.
    sessions.push(vec![
        INITIALIZE.into(),
        INITIALIZE.replace("2025-06-18", "2026-07-28"),
        bare(1, "ping"),
        INITIALIZE.replace("2025-06-18", "zz"),
        bare(2, "ping"),
        INITIALIZE.into(),
        bare(3, "ping"),
    ]);
    sessions
}

/// What the app does for a tool when it has neither speakers nor an export.
fn host_reply(open: &OpenDocument, request: &HostRequest) -> ToolReply {
    match request {
        HostRequest::Play { .. } => host_error(open, "no_audio", "Can’t play: no speakers"),
        HostRequest::Export { .. } => {
            host_error(open, "export_running", "An export is already running.")
        }
        HostRequest::Stop | HostRequest::Report => playback_reply(
            open,
            &PlaybackReport {
                state: "stopped",
                place: None,
                speed: 100,
                looping: false,
                listening: "as_written",
                export: None,
            },
        ),
    }
}

/// Answers on the socket at `path` with the real tools, for `mcp-check/compare.py`.
pub fn serve_app(path: &str) -> ! {
    let document = Mutex::new(OpenDocument::new(sample_song()));
    let _server = serve(
        Path::new(path),
        Arc::new(move |request| {
            let mut document = document.lock().expect("the document");
            let reply = call_tool(&mut document, true, &request.tool, request.arguments);
            match &reply.effect {
                Effect::Host(request) => host_reply(&document, request).into(),
                _ => reply.into(),
            }
        }),
    )
    .expect("a socket");
    loop {
        sleep(Duration::from_secs(60));
    }
}

/// The id of the ping that follows each line of a script.
const MARK: &str = "after the line";
/// How long a request may go without its reply before it counts as one that gets none. Only a few
/// do, so this may be long.
const NO_REPLY: Duration = Duration::from_secs(5);
/// The bridge answers every ping at once; this only ends a run that hangs.
const PATIENCE: Duration = Duration::from_secs(60);
/// Bridges that run at the same time.
const BRIDGES: usize = 16;

/// `replies` of every session, in order.
fn all_replies(sessions: &[Vec<String>]) -> io::Result<Vec<String>> {
    let next = AtomicUsize::new(0);
    let found: Vec<Mutex<io::Result<String>>> = sessions
        .iter()
        .map(|_| Mutex::new(Ok(String::new())))
        .collect();
    scope(|threads| {
        for _ in 0..BRIDGES {
            threads.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(lines) = sessions.get(index) else {
                        return;
                    };
                    *found[index].lock().expect("a reply") = replies(lines);
                }
            });
        }
    });
    found
        .into_iter()
        .map(|reply| reply.into_inner().expect("a reply"))
        .collect()
}

/// The id of a line that a server has to answer, when it is one.
fn request_id(line: &str) -> Option<Value> {
    let value: Value = serde_json::from_str(line.trim_start_matches('\u{feff}')).ok()?;
    value.get("method")?;
    value.get("id").cloned()
}

fn is_reply_to(line: &str, id: &Value) -> bool {
    let reply: Value = serde_json::from_str(line).expect("a reply is JSON");
    // An id such as 1.0 comes back as 1.
    match (reply["id"].as_f64(), id.as_f64()) {
        (Some(given), Some(asked)) => given.to_bits() == asked.to_bits(),
        _ => reply["id"] == *id,
    }
}

/// Takes the replies that come before the one to the mark, and the one to `id` if the mark's was
/// quicker. False when the bridge has ended.
fn take_replies(from: &Receiver<String>, id: Option<&Value>, out: &mut Vec<String>) -> bool {
    let mark = Value::from(MARK);
    let mut answered = id.is_none();
    loop {
        let Ok(line) = from.recv_timeout(PATIENCE) else {
            return false;
        };
        if is_reply_to(&line, &mark) {
            break;
        }
        answered = answered || id.is_some_and(|id| is_reply_to(&line, id));
        out.push(line);
    }
    let end = Instant::now() + NO_REPLY;
    while !answered {
        let Ok(line) = from.recv_timeout(end.saturating_duration_since(Instant::now())) else {
            break;
        };
        answered = id.is_some_and(|id| is_reply_to(&line, id));
        out.push(line);
    }
    true
}

/// What the bridge writes for `lines`, then its exit code. No app is there.
///
/// The bridge may answer in any order, so each line waits until the one before is done with. What
/// it has nothing to say about is over when it answers a ping after it.
fn replies(lines: &[String]) -> io::Result<String> {
    let mut bridge = Command::new(std::env::current_exe()?)
        .arg(BRIDGE)
        .env("TABSLINGER_MCP_SOCKET", "/nonexistent/tabslinger/mcp.sock")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut stdin = bridge.stdin.take().expect("a pipe");
    let stdout = BufReader::new(bridge.stdout.take().expect("a pipe"));
    let (sender, receiver) = channel();
    let reader = spawn(move || {
        for line in stdout.lines().map_while(Result::ok) {
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    let mut out = Vec::new();
    for line in lines {
        let ping = format!(r#"{{"jsonrpc":"2.0","id":"{MARK}","method":"ping"}}"#);
        if writeln!(stdin, "{line}\n{ping}").is_err() {
            break;
        }
        if !take_replies(&receiver, request_id(line).as_ref(), &mut out) {
            break;
        }
    }
    drop(stdin);
    reader.join().expect("the reader");
    out.extend(receiver.try_iter());
    let ok = bridge.wait()?.success();
    let text: String = out.iter().map(|line| format!("{line}\n")).collect();
    Ok(format!("{text}{}", if ok { "ok" } else { "failed" }))
}
