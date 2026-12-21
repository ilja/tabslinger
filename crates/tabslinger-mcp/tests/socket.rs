//! In-process socket transport tests.
#![cfg(unix)]

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::Shutdown;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tabslinger_core::{OpenDocument, sample_song};
use tabslinger_mcp::{CallError, Request, Response, WIRE_VERSION, call, call_tool, serve};

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("t{}{}", std::process::id(), n));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn handler() -> Arc<dyn Fn(Request) -> Response + Send + Sync> {
    let document = Mutex::new(OpenDocument::new(sample_song()));
    Arc::new(move |request| {
        call_tool(
            &mut document.lock().unwrap(),
            true,
            &request.tool,
            request.arguments,
        )
        .into()
    })
}

fn request(tool: &str, arguments: Value) -> Request {
    Request {
        v: WIRE_VERSION,
        tool: tool.into(),
        arguments: arguments.as_object().expect("object").clone(),
    }
}

fn raw_call(path: &Path, line: &[u8]) -> Response {
    let mut stream = UnixStream::connect(path).unwrap();
    let _ = stream.write_all(line);
    let _ = stream.shutdown(Shutdown::Write);
    let mut text = String::new();
    BufReader::new(&stream).read_line(&mut text).unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn serve_and_call_handle_requests_permissions_errors_and_cleanup() {
    let dir = temp_dir();
    let path = dir.join("mcp.sock");
    let server = serve(&path, handler()).unwrap();

    let outline = call(
        &path,
        &request("get_outline", json!({})),
        Duration::from_secs(2),
    )
    .unwrap();
    assert!(!outline.is_error, "{:?}", outline.result);
    assert_eq!(outline.result["document"], "d1");

    let write = call(
        &path,
        &request(
            "write_beat",
            json!({
                "document": "d1",
                "expected_revision": 0,
                "bar": 1,
                "pos": "0",
                "length": "1/4",
                "notes": [{"string": 1, "fret": 3}]
            }),
        ),
        Duration::from_secs(2),
    )
    .unwrap();
    assert!(!write.is_error, "{:?}", write.result);
    assert_eq!(write.result["revision"], 1);

    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(
        fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
        0o700
    );

    let error = serve(&path, handler()).err().unwrap();
    assert_eq!(error.kind(), std::io::ErrorKind::AddrInUse);
    let again = call(
        &path,
        &request("get_outline", json!({})),
        Duration::from_secs(2),
    )
    .unwrap();
    assert_eq!(again.result["revision"], 1);

    let wrong_version = raw_call(&path, b"{\"v\":2,\"tool\":\"get_outline\"}\n");
    assert_eq!(wrong_version.result["code"], "incompatible_app");

    let huge = vec![b'a'; 1_200_000];
    let too_large = raw_call(&path, &huge);
    assert_eq!(too_large.result["code"], "bad_request");

    let not_json = raw_call(&path, b"hello\n");
    assert_eq!(not_json.result["code"], "bad_request");

    drop(server);
    assert!(!path.exists());
    assert!(matches!(
        call(
            &path,
            &request("get_outline", json!({})),
            Duration::from_secs(2)
        ),
        Err(CallError::NotRunning)
    ));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn serve_replaces_a_stale_socket_file() {
    let dir = temp_dir();
    std::os::unix::fs::DirBuilderExt::mode(&mut fs::DirBuilder::new(), 0o700)
        .create(&dir)
        .unwrap();
    let path = dir.join("mcp.sock");
    {
        let _listener = UnixListener::bind(&path).unwrap();
    }
    assert!(path.exists());
    let server = serve(&path, handler()).unwrap();
    let outline = call(
        &path,
        &request("get_outline", json!({})),
        Duration::from_secs(2),
    )
    .unwrap();
    assert!(!outline.is_error, "{:?}", outline.result);
    assert_eq!(outline.result["document"], "d1");
    drop(server);
    let _ = fs::remove_dir_all(&dir);
}
