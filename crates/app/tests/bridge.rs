//! End-to-end test of `tabslinger mcp` over stdio against a fake app socket.

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tabslinger_core::{OpenDocument, sample_song};
use tabslinger_mcp::{Request, Response, call_tool, serve};

struct Bridge {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
}

impl Bridge {
    fn spawn(socket: &PathBuf) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_tabslinger"))
            .arg("mcp")
            .env("TABSLINGER_MCP_SOCKET", socket)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn tabslinger mcp");
        let stdin = child.stdin.take();
        let stdout = BufReader::new(child.stdout.take().expect("child stdout"));
        Self {
            child,
            stdin,
            stdout,
        }
    }

    fn send(&mut self, message: &Value) {
        let stdin = self.stdin.as_mut().expect("stdin open");
        let mut line = serde_json::to_string(message).unwrap();
        line.push('\n');
        stdin.write_all(line.as_bytes()).unwrap();
        stdin.flush().unwrap();
    }

    fn read(&mut self) -> Value {
        let mut line = String::new();
        self.stdout.read_line(&mut line).expect("read reply");
        assert!(!line.is_empty(), "bridge closed stdout");
        serde_json::from_str(&line).expect("JSON-RPC reply")
    }

    fn request(&mut self, id: u64, method: &str, params: Value) -> Value {
        self.send(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        }));
        self.read()
    }

    fn close(mut self) {
        drop(self.stdin.take());
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                assert!(status.success(), "bridge exited with {status}");
                return;
            }
            if Instant::now() >= deadline {
                let _ = self.child.kill();
                let _ = self.child.wait();
                panic!("bridge did not exit within 5 s after stdin closed");
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn socket_path() -> PathBuf {
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("tsm-{pid}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::os::unix::fs::DirBuilderExt::mode(&mut std::fs::DirBuilder::new(), 0o700)
        .create(&dir)
        .unwrap();
    dir.join("mcp.sock")
}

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

    let init = bridge.request(
        1,
        "initialize",
        json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": {"name": "test", "version": "1"}
        }),
    );
    assert_eq!(init["result"]["serverInfo"]["name"], "tabslinger");
    assert!(init["result"]["capabilities"]["tools"].is_object());
    bridge.send(&json!({
        "jsonrpc": "2.0",
        "method": "notifications/initialized"
    }));

    let list = bridge.request(2, "tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().expect("tools array");
    assert_eq!(tools.len(), 37);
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
