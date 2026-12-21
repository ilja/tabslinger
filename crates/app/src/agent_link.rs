//! The app-side agent link: socket handler, poll timer and the Edit-menu toggle.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use rune::{AppHandle, MenuItem, Tx};
use tabslinger_mcp::{Request, Response};

use crate::app_state::AppState;

pub const APP_REPLY_TIMEOUT: Duration = Duration::from_secs(25);
const APP_TIMEOUT_MESSAGE: &str = "TabSlinger did not reply in time. The call may or may not have been applied; read get_outline before retrying.";

/// The socket handler: hand the request to the UI thread and wait for its reply.
pub fn agent_handler(
    handle: AppHandle<AppState>,
) -> Arc<dyn Fn(Request) -> Response + Send + Sync> {
    let handle = Mutex::new(handle);
    Arc::new(move |request| {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let handle = handle.lock().expect("agent handle lock").clone();
        handle.update(move |state, ui| {
            let reply = state.agent_call(request, ui.clock());
            if let Some(due) = state.next_agent_deadline() {
                ui.wake_at(due);
            }
            let _ = tx.send(reply);
        });
        rx.recv_timeout(APP_REPLY_TIMEOUT)
            .unwrap_or_else(|_| Response::failure("app_timeout", APP_TIMEOUT_MESSAGE))
    })
}

/// AppSpec::poll: expire marks and re-arm the next deadline.
pub fn poll(state: &mut AppState, t: f64, tx: &mut Tx) -> bool {
    let changed = state.expire_agent_marks(t);
    if let Some(due) = state.next_agent_deadline() {
        tx.wake_at(due);
    }
    changed
}

/// The Edit-menu item, checked when agent edits are allowed.
pub fn agent_menu_item(allowed: bool) -> MenuItem<AppState> {
    MenuItem::new("Allow Agent Edits", |state: &mut AppState, _| {
        state.toggle_agent_edits();
        state.refresh_menu();
    })
    .menu("Edit")
    .id("allow-agent-edits")
    .checked(allowed)
}
