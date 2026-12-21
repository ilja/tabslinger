//! Why a call to the app failed, on every platform.

use crate::wire::{APP_TIMEOUT_MESSAGE, Response};

pub(crate) const INCOMPATIBLE_MESSAGE: &str =
    "TabSlinger is running an incompatible version. Restart the app and the MCP client.";
pub(crate) const UNAVAILABLE: &str = "Agent access is not available on Windows yet.";

#[derive(Debug)]
pub enum CallError {
    /// No socket file, or nobody listening (stale file).
    NotRunning,
    /// Connected but no complete reply in time, or the connection broke mid-call.
    Timeout,
    /// The reply was not a v1 Response.
    Incompatible(String),
    /// This platform has no transport yet.
    Unavailable,
}

impl CallError {
    /// The tool result for this error, with is_error true.
    pub fn reply(&self) -> Response {
        match self {
            CallError::NotRunning => Response::failure(
                "app_not_running",
                "TabSlinger is not running. Ask the user to open it.",
            ),
            CallError::Timeout => Response::failure("app_timeout", APP_TIMEOUT_MESSAGE),
            CallError::Incompatible(_) => {
                Response::failure("incompatible_app", INCOMPATIBLE_MESSAGE)
            }
            CallError::Unavailable => Response::failure("agent_access_unavailable", UNAVAILABLE),
        }
    }
}
