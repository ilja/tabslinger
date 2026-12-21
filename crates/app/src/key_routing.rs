//! Routing window key events to the editing session.

use rune::{KeyEvent, Tx};

use crate::app_state::AppState;

/// `AppSpec::on_key`: editor keys are always consumed, even when they do nothing.
pub fn on_key(state: &mut AppState, event: &KeyEvent, tx: &mut Tx) -> bool {
    if state.settings_dialog.open {
        return false; // the dialog's controls take the keys, not the song
    }
    let Some(key) = tabslinger_ui::editor_key(event) else {
        return false;
    };
    let _ = state.press(key); // errors are not shown until the M5 status bar
    if let Some(row) = state.score.cursor_row_key() {
        tx.scroll_into_view_in("score-scroll", row);
    }
    true
}
