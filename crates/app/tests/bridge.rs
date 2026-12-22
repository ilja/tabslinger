//! End-to-end test of `tabslinger mcp` over stdio against a fake app socket.
#![cfg(unix)]

mod common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{Bridge, socket_path};
use serde_json::{Value, json};
use tabslinger_core::{OpenDocument, sample_song};
use tabslinger_mcp::{Request, Response, call_tool, serve, serve_watching};

fn fake_handler() -> Arc<dyn Fn(Request) -> Response + Send + Sync> {
    let doc = Arc::new(Mutex::new(OpenDocument::new(sample_song())));
    Arc::new(move |request| {
        call_tool(
            &mut doc.lock().unwrap(),
            true,
            &request.tool,
            request.arguments,
        )
        .into()
    })
}

#[test]
fn bridge_answers_protocol_and_forwards_calls_to_the_app() {
    let path = socket_path();
    let mut bridge = Bridge::spawn(&path);

    let init = bridge.initialize();
    assert_eq!(init["result"]["serverInfo"]["name"], "tabslinger");
    assert!(init["result"]["capabilities"]["tools"].is_object());
    let list = bridge.request(2, "tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().expect("tools array");
    assert_eq!(tools.len(), 49);
    assert_eq!(tools[0]["name"], "get_outline");

    let no_app = bridge.request(
        3,
        "tools/call",
        json!({"name": "get_outline", "arguments": {}}),
    );
    assert_eq!(no_app["result"]["isError"], true);
    assert_eq!(
        no_app["result"]["structuredContent"],
        json!({
            "ok": false,
            "code": "app_not_running",
            "message": "TabSlinger is not running. Ask the user to open it."
        })
    );

    let _server = serve(&path, fake_handler()).expect("serve fake app");

    let outline = bridge.request(
        4,
        "tools/call",
        json!({"name": "get_outline", "arguments": {}}),
    );
    assert!(
        outline["result"].get("isError").and_then(Value::as_bool) != Some(true),
        "{outline}"
    );
    assert_eq!(outline["result"]["structuredContent"]["document"], "d1");
    assert_eq!(outline["result"]["structuredContent"]["revision"], 0);

    let bars = bridge.request(
        5,
        "tools/call",
        json!({
            "name": "get_bars",
            "arguments": {"first_bar": 4, "last_bar": 4}
        }),
    );
    let content = bars["result"]["content"]
        .as_array()
        .expect("content blocks");
    assert_eq!(content.len(), 2, "{bars}");
    assert!(
        content[1]["text"].as_str().unwrap().starts_with("track 1 "),
        "{bars}"
    );

    drop(_server);
    bridge.close();
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn the_app_hears_which_client_connected_and_that_it_left() {
    let path = socket_path();
    let (tx, rx) = std::sync::mpsc::channel();
    let tx = Mutex::new(tx);
    let _server = serve_watching(
        &path,
        fake_handler(),
        Arc::new(move |clients| tx.lock().unwrap().send(clients).unwrap()),
    )
    .expect("serve fake app");
    let next = || rx.recv_timeout(Duration::from_secs(5)).expect("a change");

    let mut bridge = Bridge::spawn(&path);
    bridge.initialize();
    assert_eq!(next(), ["test"]);

    bridge.close();
    assert_eq!(next(), Vec::<String>::new());
}

/// Protocol 2026-07-28 has no handshake: a client names itself in every request.
#[test]
fn a_client_without_a_handshake_is_heard_once() {
    let path = socket_path();
    let (tx, rx) = std::sync::mpsc::channel();
    let tx = Mutex::new(tx);
    let _server = serve_watching(
        &path,
        fake_handler(),
        Arc::new(move |clients| tx.lock().unwrap().send(clients).unwrap()),
    )
    .expect("serve fake app");
    let next = || rx.recv_timeout(Duration::from_secs(5)).expect("a change");
    let meta = json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientInfo": {"name": "agent", "title": "An Agent", "version": "1"},
        "io.modelcontextprotocol/clientCapabilities": {}
    });

    let mut bridge = Bridge::spawn(&path);
    bridge.request(1, "server/discover", json!({"_meta": meta}));
    bridge.request(2, "tools/list", json!({"_meta": meta}));
    assert_eq!(next(), ["An Agent"]);
    let outline = bridge.request(
        3,
        "tools/call",
        json!({"name": "get_outline", "arguments": {}, "_meta": meta}),
    );
    assert_eq!(outline["result"]["structuredContent"]["document"], "d1");

    bridge.close();
    assert_eq!(next(), Vec::<String>::new());
}
