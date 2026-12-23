//! What the frame's buttons, keys and menu items do to the window state.

use rune::Tx;
use tabslinger_core::{
    Cursor, CursorReadout, EditorKey, KeyEffect, LensTargets, cursor_readout, technique_status,
};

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
    /// show what went wrong. An open lens is left first; its own key only applies and closes
    /// it, and undo and redo drop its draft.
    pub fn press_key(&mut self, key: EditorKey, tx: &mut Tx) {
        let closes = self.lens_kind().map(EditorKey::Lens) == Some(key);
        if matches!(key, EditorKey::Undo | EditorKey::Redo) {
            self.cancel_lens();
        }
        let applied = if closes {
            self.apply_lens()
        } else {
            self.leave_lens()
        };
        let applied = applied.map_err(|error| error.to_string());
        let heard = self.listen_for(key);
        let pressed = match applied {
            Ok(()) if !closes => self.press_and_open(key),
            applied => applied,
        };
        self.hear(heard);
        self.report(pressed.err(), tx);
        self.reveal_cursor(tx);
    }

    /// Run a technique or editing command from a tile or a menu: it is never read as a key
    /// typed after a fret number.
    pub fn run_key_command(&mut self, key: EditorKey, tx: &mut Tx) {
        self.open.session_mut().end_digit_run();
        self.press_key(key, tx);
    }

    /// Scroll the score so that the cursor shows.
    pub fn reveal_cursor(&self, tx: &mut Tx) {
        if let Some(target) = self.score.cursor_reveal_key() {
            tx.scroll_into_view_in("score-scroll", target);
        }
    }

    /// Show `message` in the status bar for a while, or clear what it shows.
    pub fn report(&mut self, message: Option<String>, tx: &mut Tx) {
        self.status_error = message.map(|message| StatusError {
            message,
            until: tx.clock() + STATUS_ERROR_SECONDS,
        });
        if let Some(error) = &self.status_error {
            tx.wake_at(error.until);
        }
    }

    /// Leave an open lens, then put the cursor at `cursor`.
    pub fn place_cursor(&mut self, cursor: Cursor) {
        self.apply_lens_or_report();
        self.open.session_mut().set_cursor(cursor);
        self.refresh_score();
    }

    /// Leave an open lens where nothing can show an error at once, as for a press beside
    /// it: the error stays until a key.
    pub fn apply_lens_or_report(&mut self) {
        if let Err(error) = self.leave_lens() {
            self.report_until_a_key(error.to_string());
        }
    }

    /// Show `message` until a key, where no clock is at hand to time it.
    pub(crate) fn report_until_a_key(&mut self, message: String) {
        self.status_error = Some(StatusError {
            message,
            until: f64::INFINITY,
        });
    }

    fn press_and_open(&mut self, key: EditorKey) -> Result<(), String> {
        let effect = self.press(key).map_err(|error| error.to_string())?;
        match (key, effect) {
            (_, KeyEffect::OpenLens { lens, .. }) => self.open_lens(lens),
            // A string key moved the typed fret, and is no technique then.
            (_, KeyEffect::Edited(_)) => Ok(()),
            (EditorKey::Lens(_), _) => {
                let targets = LensTargets::of(self.open.session());
                match technique_status(key, &targets).blocked {
                    Some(reason) => Err(reason.to_string()),
                    None => Ok(()),
                }
            }
            _ => Ok(()),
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
            Some(error) if error.until.is_finite() => {
                tx.wake_at(error.until);
                false
            }
            _ => false,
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

    /// Show the score at `zoom` and remember it. The notes take their new size at once, so the
    /// paper under them has to as well.
    pub fn set_zoom(&mut self, zoom: Zoom, tx: &mut Tx) {
        tx.instant();
        self.change_settings(|settings| settings.zoom = zoom);
    }

    pub fn zoom_in(&mut self, tx: &mut Tx) {
        self.set_zoom(self.settings.zoom.stepped_in(), tx);
    }

    pub fn zoom_out(&mut self, tx: &mut Tx) {
        self.set_zoom(self.settings.zoom.stepped_out(), tx);
    }

    pub fn zoom_reset(&mut self, tx: &mut Tx) {
        self.set_zoom(Zoom::default(), tx);
    }
}
