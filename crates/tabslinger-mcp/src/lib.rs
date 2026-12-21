//! MCP bridge, socket transport and tool dispatch for the running TabSlinger app.

mod args;
mod batch;
mod bridge;
mod call_tool;
mod files;
mod read_tools;
mod replies;
mod socket;
mod tool_table;
mod wire;

pub use bridge::run_bridge;
pub use call_tool::{Effect, ToolReply, call_tool};
/// The app's Open and Save share the file tools' capped read and atomic write.
pub use files::{read as read_document, write_atomic};
pub use socket::{CallError, SocketServer, call, serve, socket_path};
pub use tool_table::{TOOLS, ToolDef, ToolKind};
pub use wire::{APP_TIMEOUT_MESSAGE, Request, Response, WIRE_VERSION};
