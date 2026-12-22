//! MCP bridge, socket transport and tool dispatch for the running TabSlinger app.

mod agent_setup;
mod args;
mod arguments;
mod batch;
mod bridge;
mod call_tool;
mod files;
mod host_tools;
#[cfg(unix)]
mod presence;
mod read_tools;
mod replies;
mod schema;
#[cfg(unix)]
mod socket;
#[cfg(not(unix))]
#[path = "socket_unsupported.rs"]
mod socket;
mod socket_error;
mod tool_table;
mod wire;

pub use agent_setup::{SetupChoice, passing_place};
pub use bridge::run_bridge;
pub use call_tool::{Effect, ToolReply, call_tool};
/// The app's Open and Save share the file tools' capped read and atomic write.
pub use files::{read as read_document, write_atomic};
pub use host_tools::{ExportReport, HostRequest, PlaybackReport, host_error, playback_reply};
pub use socket::{SocketServer, call, serve, serve_watching, socket_path};
pub use socket_error::CallError;
pub use tool_table::{TOOLS, ToolDef, ToolKind};
pub use wire::{APP_TIMEOUT_MESSAGE, AgentsChanged, Request, Response, WIRE_VERSION};
