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
const MAX_NAME_CHARS: usize = 64;
/// How long a bridge waits before it looks for the app again.
const RETRY: Duration = Duration::from_secs(1);
/// How long it waits after a reply: that app is too old for presence, and asking costs it work.
const OLD_APP_RETRY: Duration = Duration::from_secs(30);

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
        list.insert(number, shown_name(name));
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

/// The client chose `name`: keep it from adding lines, reordering text or filling the window.
fn shown_name(name: &str) -> String {
    name.chars()
        .filter(|&c| !c.is_control() && !breaks_or_reorders(c))
        .take(MAX_NAME_CHARS)
        .collect()
}

/// Line and paragraph separators and the bidirectional controls.
fn breaks_or_reorders(c: char) -> bool {
    matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// Tell the app at `path` that `client` is connected, for as long as this process lives.
pub(crate) fn announce(path: PathBuf, client: String) {
    let spawned = thread::Builder::new()
        .name("tabslinger-mcp-presence".into())
        .spawn(move || {
            loop {
                // Fails while the app is closed, and ends when it quits.
                let pause = match stay(&path, &client) {
                    Ok(reply) if reply > 0 => OLD_APP_RETRY,
                    _ => RETRY,
                };
                thread::sleep(pause);
            }
        });
    if let Err(error) = spawned {
        eprintln!("tabslinger mcp: {error}");
    }
}

/// Hold a presence connection until the app ends it. Returns the length of what it sent.
fn stay(path: &Path, client: &str) -> io::Result<usize> {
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
    stream.read_to_end(&mut Vec::new())
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader};
    use std::os::unix::net::UnixListener;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    #[test]
    fn a_shown_name_is_one_short_line_in_reading_order() {
        let heard = Arc::new(Mutex::new(Vec::new()));
        let told = Arc::clone(&heard);
        let presences = Presences::new(Arc::new(move |clients| *told.lock().unwrap() = clients));
        let hostile = format!(
            "A\n\r\u{2028}\u{202e}\u{2066}\u{200f}\tgent{}",
            "é".repeat(100)
        );

        presences.join(&hostile).expect("a place");

        let shown = format!("Agent{}", "é".repeat(59));
        assert_eq!(*heard.lock().unwrap(), [shown]);
    }

    /// An app from before presence takes the request for a tool call and replies.
    #[test]
    fn an_app_that_replies_is_not_asked_again_at_once() {
        let path = std::env::temp_dir().join(format!("tsm-old-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).unwrap();
        let asked = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&asked);
        thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                BufReader::new(&stream)
                    .read_line(&mut String::new())
                    .unwrap();
                count.fetch_add(1, Ordering::AcqRel);
                stream.write_all(b"unknown_tool\n").unwrap();
            }
        });

        announce(path.clone(), "agent".into());
        thread::sleep(RETRY * 5 / 2);

        assert_eq!(asked.load(Ordering::Acquire), 1);
        let _ = std::fs::remove_file(&path);
    }
}
