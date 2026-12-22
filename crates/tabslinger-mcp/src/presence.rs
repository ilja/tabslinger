//! Which agents are connected. A bridge holds one socket connection open for as long as its
//! MCP client is there, and names the client on it.

use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use serde_json::{Map, Value};

use crate::wire::{AgentsChanged, Request, WIRE_VERSION};

/// The request that opens a presence connection. It is not a tool.
pub(crate) const PRESENCE_REQUEST: &str = "agent_presence";
const CLIENT_KEY: &str = "client";
const MAX_AGENTS: usize = 64;
/// How long a bridge waits before it looks for the app again.
const RETRY: Duration = Duration::from_secs(1);

pub(crate) struct Presences {
    changed: AgentsChanged,
    /// The connected clients by arrival, and the number of the next one.
    clients: Mutex<(BTreeMap<u64, String>, u64)>,
}

impl Presences {
    pub(crate) fn new(changed: AgentsChanged) -> Self {
        Self {
            changed,
            clients: Mutex::default(),
        }
    }

    /// Count the agent of `request` until its connection ends.
    pub(crate) fn hold(&self, request: &Request, mut stream: &UnixStream) {
        let name = request.arguments.get(CLIENT_KEY).and_then(Value::as_str);
        let Some(number) = self.join(name.unwrap_or_default()) else {
            return;
        };
        if stream.set_read_timeout(None).is_ok() {
            let _ = io::copy(&mut stream, &mut io::sink());
        }
        self.leave(number);
    }

    fn join(&self, name: &str) -> Option<u64> {
        let mut clients = self.clients.lock().expect("agent list lock");
        let (list, next) = &mut *clients;
        if list.len() >= MAX_AGENTS {
            return None;
        }
        let number = *next;
        *next += 1;
        list.insert(number, name.to_owned());
        // Told under the lock, so that changes arrive in order.
        (self.changed)(list.values().cloned().collect());
        Some(number)
    }

    fn leave(&self, number: u64) {
        let mut clients = self.clients.lock().expect("agent list lock");
        clients.0.remove(&number);
        (self.changed)(clients.0.values().cloned().collect());
    }
}

/// Tell the app at `path` that `client` is connected, for as long as this process lives.
pub(crate) fn announce(path: PathBuf, client: String) {
    let spawned = thread::Builder::new()
        .name("tabslinger-mcp-presence".into())
        .spawn(move || {
            loop {
                // Fails while the app is closed, and ends when it quits.
                let _ = stay(&path, &client);
                thread::sleep(RETRY);
            }
        });
    if let Err(error) = spawned {
        eprintln!("tabslinger mcp: {error}");
    }
}

fn stay(path: &Path, client: &str) -> io::Result<()> {
    let mut arguments = Map::new();
    arguments.insert(CLIENT_KEY.into(), client.into());
    let request = Request {
        v: WIRE_VERSION,
        tool: PRESENCE_REQUEST.into(),
        arguments,
    };
    let mut line = serde_json::to_string(&request)?;
    line.push('\n');
    let mut stream = UnixStream::connect(path)?;
    stream.write_all(line.as_bytes())?;
    stream.read_to_end(&mut Vec::new())?;
    Ok(())
}
