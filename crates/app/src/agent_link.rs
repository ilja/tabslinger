//! The app-side agent link: socket handler and poll timer.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use rune::{AppHandle, Tx};
use tabslinger_mcp::{APP_TIMEOUT_MESSAGE, Request, Response};

use crate::app_state::AppState;

pub const APP_REPLY_TIMEOUT: Duration = Duration::from_secs(25);

/// The socket handler: hand the request to the UI thread and wait for its reply.
pub fn agent_handler(
    handle: AppHandle<AppState>,
    timeout: Duration,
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
        rx.recv_timeout(timeout)
            .unwrap_or_else(|_| Response::failure("app_timeout", APP_TIMEOUT_MESSAGE))
    })
}

/// AppSpec::poll: expire marks and re-arm the next deadline.
pub fn poll(state: &mut AppState, t: f64, tx: &mut Tx) -> bool {
    let marks = state.expire_agent_marks(t);
    let playing = state.playback_poll(t, tx);
    if let Some(due) = state.next_agent_deadline() {
        tx.wake_at(due);
    }
    marks || playing
}
