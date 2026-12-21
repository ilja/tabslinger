//! End-to-end test of `tabslinger mcp` over stdio against a fake app socket.
#![cfg(unix)]

mod common;

use std::sync::{Arc, Mutex};

use common::{Bridge, socket_path};
use serde_json::{Value, json};
use tabslinger_core::{OpenDocument, sample_song};
use tabslinger_mcp::{Request, Response, call_tool, serve};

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
    assert_eq!(tools.len(), 42);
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
