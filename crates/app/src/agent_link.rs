//! The app-side agent link: socket handler and poll timer.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use rune::{AppHandle, Tx};
use tabslinger_mcp::{APP_TIMEOUT_MESSAGE, Request, Response};

use crate::app_state::AppState;
use crate::export::Outcome;

pub const APP_REPLY_TIMEOUT: Duration = Duration::from_secs(25);
/// How long an export_audio call waits for its file before it answers that it goes on. With the
/// wait for the app it stays under what the bridge waits.
const EXPORT_WAIT: Duration = Duration::from_secs(20);

/// The socket handler: hand the request to the UI thread and wait for its reply.
pub fn agent_handler(
    handle: AppHandle<AppState>,
    timeout: Duration,
) -> Arc<dyn Fn(Request) -> Response + Send + Sync> {
    let handle = Mutex::new(handle);
    Arc::new(move |request| {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let handle = handle.lock().expect("agent handle lock").clone();
        let exports = request.tool == "export_audio";
        handle.update(move |state, ui| {
            let reply = state.agent_call(request, ui.clock());
            if let Some(due) = state.next_agent_deadline() {
                ui.wake_at(due);
            }
            // Play and export go on over the next frames.
            ui.request_poll();
            let export = (exports && !reply.is_error)
                .then(|| state.export.waiter.take())
                .flatten();
            let _ = tx.send((reply, export));
        });
        match rx.recv_timeout(timeout) {
            Ok((reply, Some(export))) => finished(reply, export.recv_timeout(EXPORT_WAIT).ok()),
            Ok((reply, None)) => reply,
            Err(_) => Response::failure("app_timeout", APP_TIMEOUT_MESSAGE),
        }
    })
}

/// The reply of export_audio once its file is written, or as it was when that takes longer.
pub(crate) fn finished(mut reply: Response, outcome: Option<Outcome>) -> Response {
    match outcome {
        Some(Outcome::Done(seconds)) => {
            if let Some(export) = reply.result.get_mut("export") {
                export["state"] = "done".into();
                export["progress"] = 1.0.into();
                export["seconds"] = ((seconds * 10.0).round() / 10.0).into();
            }
            reply
        }
        Some(Outcome::Failed(reason)) => Response::failure("export_failed", &reason),
        Some(Outcome::Cancelled) => {
            Response::failure("export_cancelled", "The user cancelled the export.")
        }
        None => reply,
    }
}

/// AppSpec::poll: expire marks and re-arm the next deadline.
pub fn poll(state: &mut AppState, t: f64, tx: &mut Tx) -> bool {
    let marks = state.expire_agent_marks(t);
    let playing = state.playback_poll(t, tx);
    let exporting = state.export_poll(tx);
    if let Some(due) = state.next_agent_deadline() {
        tx.wake_at(due);
    }
    marks || playing || exporting
}
