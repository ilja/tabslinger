//! Where there is no private local socket yet, such as Windows, agents cannot reach the app.

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use crate::socket_error::CallError;
use crate::wire::{AgentsChanged, Request, Response};

/// Never made: `serve` always fails here.
pub enum SocketServer {}

fn unsupported() -> io::Error {
    io::Error::new(ErrorKind::Unsupported, crate::socket_error::UNAVAILABLE)
}

pub fn socket_path() -> io::Result<PathBuf> {
    Err(unsupported())
}

pub fn serve(
    _: &Path,
    _: Arc<dyn Fn(Request) -> Response + Send + Sync>,
) -> io::Result<SocketServer> {
    Err(unsupported())
}

pub fn serve_watching(
    _: &Path,
    _: Arc<dyn Fn(Request) -> Response + Send + Sync>,
    _: AgentsChanged,
) -> io::Result<SocketServer> {
    Err(unsupported())
}

/// Without a socket there is nobody to tell.
pub(crate) fn announce(_: PathBuf, _: String) {}

pub fn call(_: &Path, _: &Request, _: Duration) -> Result<Response, CallError> {
    Err(CallError::Unavailable)
}
