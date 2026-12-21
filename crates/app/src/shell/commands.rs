//! What the frame's buttons, keys and menu items do to the window state.

use rune::Tx;
use tabslinger_core::{CursorReadout, EditorKey, cursor_readout};

use crate::app_state::AppState;
use crate::zoom::Zoom;

/// An editing error stays this long unless another key is pressed.
pub const STATUS_ERROR_SECONDS: f64 = 4.0;

/// An editing error and the poll-clock time it goes away.
#[derive(Debug, Clone, PartialEq)]
pub struct StatusError {
    pub message: String,
    pub until: f64,
}

impl AppState {
    /// Press one editing key, as the keyboard and the toolbar do: keep the cursor in view and
    /// show what went wrong.
    pub fn press_key(&mut self, key: EditorKey, tx: &mut Tx) {
        self.status_error = self.press(key).err().map(|error| StatusError {
            message: error.to_string(),
            until: tx.clock() + STATUS_ERROR_SECONDS,
        });
        if let Some(error) = &self.status_error {
            tx.wake_at(error.until);
        }
        if let Some(target) = self.score.cursor_reveal_key() {
            tx.scroll_into_view_in("score-scroll", target);
        }
    }

    /// Any key ends an error's time; the next poll clears it and redraws.
    pub fn dismiss_status(&mut self, tx: &mut Tx) {
        if let Some(error) = &mut self.status_error {
            error.until = tx.clock();
            tx.request_poll();
        }
    }

    /// Clear an error whose time passed; true when it cleared.
    pub fn expire_status(&mut self, now: f64, tx: &mut Tx) -> bool {
        match &self.status_error {
            Some(error) if now >= error.until => {
                self.status_error = None;
                true
            }
            Some(error) => {
                tx.wake_at(error.until);
                false
            }
            None => false,
        }
    }

    pub fn readout(&self) -> CursorReadout {
        let session = self.open.session();
        cursor_readout(
            session.document().song(),
            session.cursor(),
            session.note_value(),
        )
    }

    /// Show the score at `zoom` and remember it.
    pub fn set_zoom(&mut self, zoom: Zoom) {
        self.change_settings(|settings| settings.zoom = zoom);
    }

    pub fn zoom_in(&mut self) {
        self.set_zoom(self.settings.zoom.stepped_in());
    }

    pub fn zoom_out(&mut self) {
        self.set_zoom(self.settings.zoom.stepped_out());
    }

    pub fn zoom_reset(&mut self) {
        self.set_zoom(Zoom::default());
    }
}
