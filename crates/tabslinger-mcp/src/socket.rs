//! Unix domain socket transport between the MCP bridge and the app.

use std::ffi::OsString;
use std::fs::{self, DirBuilder, Permissions};
use std::io::{self, BufRead, BufReader, ErrorKind, Read, Write};
use std::net::Shutdown;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub(crate) use crate::presence::announce;
use crate::presence::{PRESENCE_REQUEST, Presences};
use crate::socket_error::{CallError, INCOMPATIBLE_MESSAGE};
use crate::wire::{AgentsChanged, Request, Response, WIRE_VERSION};

pub const SOCKET_ENV: &str = "TABSLINGER_MCP_SOCKET";
const MAX_SOCKET_PATH: usize = 104;
const MAX_LINE: usize = 1_048_576 + 65_536;
const IO_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_CONNECTIONS: usize = 16;
/// Pause before accepting again when the server is full or accept failed.
const ACCEPT_RETRY: Duration = Duration::from_millis(20);
const BAD_REQUEST_MESSAGE: &str = "The request was not a v1 TabSlinger request.";

/// The socket both sides use. `TABSLINGER_MCP_SOCKET` (must be absolute) wins; otherwise macOS
/// `$HOME/Library/Application Support/dev.ilja.tabslinger/mcp/mcp.sock`, and elsewhere
/// `$HOME/.local/state/dev.ilja.tabslinger/mcp/mcp.sock`. Only `HOME` counts, because an MCP
/// host may start the bridge without the desktop session's other variables.
pub fn socket_path() -> io::Result<PathBuf> {
    resolve_socket_path(std::env::var_os(SOCKET_ENV), std::env::var_os("HOME"))
}

fn resolve_socket_path(path: Option<OsString>, home: Option<OsString>) -> io::Result<PathBuf> {
    if let Some(path) = path
        && !path.is_empty()
    {
        let path = PathBuf::from(path);
        if !path.is_absolute() {
            return Err(invalid_input(
                "TABSLINGER_MCP_SOCKET must be an absolute path",
            ));
        }
        return Ok(path);
    }
    let home = home.ok_or_else(|| io::Error::new(ErrorKind::NotFound, "HOME is not set"))?;
    let data = if cfg!(target_os = "macos") {
        "Library/Application Support"
    } else {
        ".local/state"
    };
    Ok(PathBuf::from(home)
        .join(data)
        .join("dev.ilja.tabslinger")
        .join("mcp")
        .join("mcp.sock"))
}

/// A listening socket; dropping it stops the accept thread and removes the socket file.
pub struct SocketServer {
    path: PathBuf,
    stop: Arc<AtomicBool>,
    accept: Option<JoinHandle<()>>,
}

impl SocketServer {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for SocketServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let _ = UnixStream::connect(&self.path);
        if let Some(accept) = self.accept.take() {
            let _ = accept.join();
        }
        let _ = fs::remove_file(&self.path);
    }
}

/// One running connection; frees its place on drop, also when the handler panics.
struct Slot(Arc<AtomicUsize>);

impl Slot {
    fn take(active: &Arc<AtomicUsize>) -> Self {
        active.fetch_add(1, Ordering::AcqRel);
        Self(Arc::clone(active))
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

fn invalid_input(message: &str) -> io::Error {
    io::Error::new(ErrorKind::InvalidInput, message)
}

/// Listen on `path` and answer each connection with `handler` on its own thread.
/// Err(AddrInUse) when a live app already listens there.
pub fn serve(
    path: &Path,
    handler: Arc<dyn Fn(Request) -> Response + Send + Sync>,
) -> io::Result<SocketServer> {
    serve_watching(path, handler, Arc::new(|_| {}))
}

/// `serve`, and tell `agents` whenever an agent connects or leaves.
pub fn serve_watching(
    path: &Path,
    handler: Arc<dyn Fn(Request) -> Response + Send + Sync>,
    agents: AgentsChanged,
) -> io::Result<SocketServer> {
    if path.as_os_str().as_bytes().len() >= MAX_SOCKET_PATH {
        return Err(invalid_input("socket path is too long"));
    }
    let dir = path
        .parent()
        .ok_or_else(|| invalid_input("socket path has no directory"))?;
    if let Some(parent) = dir.parent() {
        fs::create_dir_all(parent)?;
    }
    // Only chmod a directory made here. A private directory of another user fails at bind.
    match DirBuilder::new().mode(0o700).create(dir) {
        Ok(()) => fs::set_permissions(dir, Permissions::from_mode(0o700))?,
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            let metadata = fs::symlink_metadata(dir)?;
            if !metadata.is_dir() {
                return Err(invalid_input("socket directory is not a directory"));
            }
            if metadata.permissions().mode() & 0o077 != 0 {
                return Err(invalid_input("socket directory is open to other users"));
            }
        }
        Err(error) => return Err(error),
    }

    match UnixStream::connect(path) {
        Ok(_) => {
            return Err(io::Error::new(
                ErrorKind::AddrInUse,
                "another TabSlinger is listening",
            ));
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) if error.kind() == ErrorKind::ConnectionRefused => {
            let metadata = fs::symlink_metadata(path)?;
            if !metadata.file_type().is_socket() {
                return Err(error);
            }
            fs::remove_file(path)?;
        }
        Err(error) => return Err(error),
    }

    let listener = UnixListener::bind(path)?;
    fs::set_permissions(path, Permissions::from_mode(0o600))?;

    let stop = Arc::new(AtomicBool::new(false));
    let stop_accept = Arc::clone(&stop);
    let accept_handler = Arc::clone(&handler);
    let presences = Arc::new(Presences::new(agents));
    let accept = thread::Builder::new()
        .name("tabslinger-mcp-accept".into())
        .spawn(move || {
            let active = Arc::new(AtomicUsize::new(0));
            for incoming in listener.incoming() {
                if stop_accept.load(Ordering::Acquire) {
                    return;
                }
                let Ok(stream) = incoming else {
                    thread::sleep(ACCEPT_RETRY);
                    continue;
                };
                while active.load(Ordering::Acquire) >= MAX_CONNECTIONS {
                    if stop_accept.load(Ordering::Acquire) {
                        return;
                    }
                    thread::sleep(ACCEPT_RETRY);
                }
                let handler = Arc::clone(&accept_handler);
                let slot = Slot::take(&active);
                let presences = Arc::clone(&presences);
                let _ = thread::Builder::new()
                    .name("tabslinger-mcp-conn".into())
                    .spawn(move || {
                        handle_connection(stream, handler, slot, &presences);
                    });
            }
        })?;

    Ok(SocketServer {
        path: path.to_path_buf(),
        stop,
        accept: Some(accept),
    })
}

fn handle_connection(
    stream: UnixStream,
    handler: Arc<dyn Fn(Request) -> Response + Send + Sync>,
    slot: Slot,
    presences: &Presences,
) {
    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
    let mut line = String::new();
    let mut reader = BufReader::new(&stream).take((MAX_LINE + 1) as u64);
    let response = match reader.read_line(&mut line) {
        Ok(_) if line.len() <= MAX_LINE + 1 && line.ends_with('\n') => {
            match serde_json::from_str::<Request>(&line) {
                Ok(request) if request.v == WIRE_VERSION && request.tool == PRESENCE_REQUEST => {
                    // It stays for hours, so it must not take a call's place.
                    drop(slot);
                    return presences.hold(&request, &stream);
                }
                Ok(request) if request.v == WIRE_VERSION => handler(request),
                Ok(_) => Response::failure("incompatible_app", INCOMPATIBLE_MESSAGE),
                Err(_) => Response::failure("bad_request", BAD_REQUEST_MESSAGE),
            }
        }
        _ => Response::failure("bad_request", BAD_REQUEST_MESSAGE),
    };
    if let Ok(mut text) = serde_json::to_string(&response) {
        text.push('\n');
        let mut writer = &stream;
        let _ = writer.write_all(text.as_bytes());
        let _ = writer.flush();
    }
}

/// Send one request and wait for its reply (blocking; the bridge runs it in spawn_blocking).
pub fn call(path: &Path, request: &Request, timeout: Duration) -> Result<Response, CallError> {
    let mut stream = UnixStream::connect(path).map_err(|_| CallError::NotRunning)?;
    stream
        .set_read_timeout(Some(timeout))
        .map_err(|_| CallError::Timeout)?;
    stream
        .set_write_timeout(Some(IO_TIMEOUT))
        .map_err(|_| CallError::Timeout)?;
    let mut text = serde_json::to_string(request)
        .map_err(|error| CallError::Incompatible(error.to_string()))?;
    text.push('\n');
    stream
        .write_all(text.as_bytes())
        .map_err(|_| CallError::Timeout)?;
    let _ = stream.flush();
    let _ = stream.shutdown(Shutdown::Write);

    let mut line = String::new();
    let mut reader = BufReader::new(&stream);
    match reader.read_line(&mut line) {
        Ok(0) => return Err(CallError::Timeout),
        Ok(_) => {}
        Err(_) => return Err(CallError::Timeout),
    }
    if !line.ends_with('\n') {
        return Err(CallError::Timeout);
    }
    let response: Response =
        serde_json::from_str(&line).map_err(|error| CallError::Incompatible(error.to_string()))?;
    if response.v != WIRE_VERSION {
        return Err(CallError::Incompatible(format!(
            "wire version {}",
            response.v
        )));
    }
    Ok(response)
}

#[cfg(test)]
mod tests {
    use std::sync::{Condvar, Mutex};

    use super::*;

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    fn temp_dir() -> PathBuf {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("tsm-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn echo_handler() -> Arc<dyn Fn(Request) -> Response + Send + Sync> {
        Arc::new(|request| Response {
            v: WIRE_VERSION,
            is_error: false,
            result: serde_json::json!({"ok": true, "document": "d1", "tool": request.tool}),
        })
    }

    fn get_outline() -> Request {
        Request {
            v: WIRE_VERSION,
            tool: "get_outline".into(),
            arguments: serde_json::Map::new(),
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
    fn serve_handles_calls_sets_modes_and_cleans_up_on_drop() {
        let dir = temp_dir();
        let path = dir.join("mcp.sock");
        let server = serve(&path, echo_handler()).unwrap();
        assert_eq!(server.path(), path);

        let response = call(&path, &get_outline(), Duration::from_secs(2)).unwrap();
        assert!(!response.is_error);
        assert_eq!(response.result["document"], "d1");

        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
            0o700
        );

        drop(server);
        assert!(!path.exists());
        assert!(matches!(
            call(&path, &get_outline(), Duration::from_secs(2)),
            Err(CallError::NotRunning)
        ));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn second_serve_on_a_live_socket_reports_addr_in_use() {
        let dir = temp_dir();
        let path = dir.join("mcp.sock");
        let server = serve(&path, echo_handler()).unwrap();
        let error = serve(&path, echo_handler()).err().unwrap();
        assert_eq!(error.kind(), ErrorKind::AddrInUse);
        assert!(call(&path, &get_outline(), Duration::from_secs(2)).is_ok());
        drop(server);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn raw_bad_requests_get_bad_request_or_incompatible_app() {
        let dir = temp_dir();
        let path = dir.join("mcp.sock");
        let server = serve(&path, echo_handler()).unwrap();

        let wrong_version = raw_call(&path, b"{\"v\":2,\"tool\":\"get_outline\"}\n");
        assert_eq!(wrong_version.result["code"], "incompatible_app");

        let not_json = raw_call(&path, b"hello\n");
        assert_eq!(not_json.result["code"], "bad_request");

        let huge = vec![b'a'; 1_200_000];
        let too_large = raw_call(&path, &huge);
        assert_eq!(too_large.result["code"], "bad_request");

        drop(server);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_full_server_waits_for_a_connection_to_end() {
        let dir = temp_dir();
        let path = dir.join("mcp.sock");
        let entered = Arc::new(AtomicUsize::new(0));
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let (in_handler, held) = (Arc::clone(&entered), Arc::clone(&gate));
        let echo = echo_handler();
        let server = serve(
            &path,
            Arc::new(move |request: Request| {
                if request.tool == "hold" {
                    in_handler.fetch_add(1, Ordering::AcqRel);
                    let (open, opened) = &*held;
                    let open = open.lock().unwrap();
                    drop(opened.wait_while(open, |open| !*open).unwrap());
                }
                echo(request)
            }),
        )
        .unwrap();
        let hold = Request {
            tool: "hold".into(),
            ..get_outline()
        };
        let holding: Vec<_> = (0..MAX_CONNECTIONS)
            .map(|_| {
                let (path, hold) = (path.clone(), hold.clone());
                thread::spawn(move || call(&path, &hold, Duration::from_secs(4)).is_ok())
            })
            .collect();
        while entered.load(Ordering::Acquire) < MAX_CONNECTIONS {
            thread::sleep(ACCEPT_RETRY);
        }

        let refused = call(&path, &get_outline(), Duration::from_millis(100));
        assert!(matches!(refused, Err(CallError::Timeout)), "{refused:?}");

        *gate.0.lock().unwrap() = true;
        gate.1.notify_all();
        assert!(holding.into_iter().all(|call| call.join().unwrap()));
        assert!(call(&path, &get_outline(), Duration::from_secs(2)).is_ok());
        drop(server);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn connected_agents_take_no_call_places() {
        let dir = temp_dir();
        let path = dir.join("mcp.sock");
        let server = serve(&path, echo_handler()).unwrap();
        let line = format!("{{\"v\":{WIRE_VERSION},\"tool\":\"{PRESENCE_REQUEST}\"}}\n");
        let agents: Vec<UnixStream> = (0..MAX_CONNECTIONS)
            .map(|_| {
                let mut stream = UnixStream::connect(&path).unwrap();
                stream.write_all(line.as_bytes()).unwrap();
                stream
            })
            .collect();

        let answered = call(&path, &get_outline(), Duration::from_secs(2));
        assert!(answered.is_ok(), "{answered:?}");
        drop(agents);
        drop(server);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_panicked_or_closed_connection_frees_its_place() {
        let dir = temp_dir();
        let path = dir.join("mcp.sock");
        let echo = echo_handler();
        let server = serve(
            &path,
            Arc::new(move |request: Request| {
                assert_ne!(request.tool, "panic", "a handler that fails");
                echo(request)
            }),
        )
        .unwrap();
        let panic = Request {
            tool: "panic".into(),
            ..get_outline()
        };
        for _ in 0..=MAX_CONNECTIONS {
            assert!(call(&path, &panic, Duration::from_secs(2)).is_err());
            drop(UnixStream::connect(&path).unwrap());
        }
        assert!(call(&path, &get_outline(), Duration::from_secs(2)).is_ok());
        drop(server);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn serve_replaces_a_stale_socket_file() {
        let dir = temp_dir();
        DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let path = dir.join("mcp.sock");
        {
            let _listener = UnixListener::bind(&path).unwrap();
        }
        assert!(path.exists());
        let server = serve(&path, echo_handler()).unwrap();
        let response = call(&path, &get_outline(), Duration::from_secs(2)).unwrap();
        assert_eq!(response.result["tool"], "get_outline");
        drop(server);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn call_times_out_when_the_app_never_replies() {
        let dir = temp_dir();
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("mcp.sock");
        let listener = UnixListener::bind(&path).unwrap();
        let handle = thread::spawn(move || {
            let _accepted = listener.accept();
            thread::sleep(Duration::from_millis(400));
        });
        let result = call(&path, &get_outline(), Duration::from_millis(50));
        assert!(matches!(result, Err(CallError::Timeout)));
        handle.join().unwrap();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn serve_refuses_a_shared_directory_and_leaves_its_mode() {
        let dir = temp_dir();
        fs::create_dir_all(&dir).unwrap();
        fs::set_permissions(&dir, Permissions::from_mode(0o755)).unwrap();
        assert!(serve(&dir.join("mcp.sock"), echo_handler()).is_err());
        assert_eq!(
            fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
            0o755
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_relative_socket_override_is_rejected() {
        assert!(resolve_socket_path(Some("x.sock".into()), None).is_err());
        assert_eq!(
            resolve_socket_path(Some("/tmp/x.sock".into()), None).unwrap(),
            PathBuf::from("/tmp/x.sock")
        );
    }

    #[test]
    fn the_default_socket_path_depends_on_home_alone() {
        let path = resolve_socket_path(None, Some("/home/a".into())).unwrap();
        assert!(path.starts_with("/home/a"), "{path:?}");
        assert!(path.ends_with("dev.ilja.tabslinger/mcp/mcp.sock"));
    }
}
