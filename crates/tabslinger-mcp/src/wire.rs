//! Socket protocol types between the MCP bridge and the app.

use serde::{Deserialize, Serialize};

pub const WIRE_VERSION: u32 = 1;
/// Message of an app_timeout reply.
pub const APP_TIMEOUT_MESSAGE: &str = "TabSlinger did not reply in time. The call may or may not have been applied; read get_outline before retrying.";

/// Called with the client name of every connected agent; empty when a client gave none.
pub type AgentsChanged = std::sync::Arc<dyn Fn(Vec<String>) + Send + Sync>;

/// Bridge to app: one per connection, one line of compact JSON.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Request {
    pub v: u32,
    pub tool: String,
    #[serde(default)]
    pub arguments: serde_json::Map<String, serde_json::Value>,
}

/// App to bridge: one line of compact JSON, then the app closes the connection.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Response {
    pub v: u32,
    pub is_error: bool,
    pub result: serde_json::Value,
}

impl Response {
    /// `{"ok":false,"code":code,"message":message}` with is_error true.
    pub fn failure(code: &str, message: &str) -> Self {
        Self {
            v: WIRE_VERSION,
            is_error: true,
            result: serde_json::json!({
                "ok": false,
                "code": code,
                "message": message,
            }),
        }
    }
}

impl From<crate::ToolReply> for Response {
    fn from(reply: crate::ToolReply) -> Self {
        Self {
            v: WIRE_VERSION,
            is_error: reply.is_error,
            result: reply.result,
        }
    }
}
