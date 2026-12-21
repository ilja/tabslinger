//! Routing window key events to the editing session.

use rune::{KeyEvent, Tx};
use tabslinger_core::EditorKey;

use crate::app_state::AppState;

/// `AppSpec::on_key`: editor keys are consumed, even when they do nothing, except while a
/// text field has focus, and Escape without a selection.
pub fn on_key(state: &mut AppState, event: &KeyEvent, tx: &mut Tx) -> bool {
    // Dialog controls and text fields take the keys, not the song.
    if state.settings_dialog.open || tx.text_focused() {
        return false;
    }
    let Some(key) = tabslinger_ui::editor_key(event) else {
        return false;
    };
    if key == EditorKey::ClearSelection && state.open.session().selection().is_none() {
        return false;
    }
    let _ = state.press(key); // errors are not shown until the M5 status bar
    if let Some(row) = state.score.cursor_row_key() {
        tx.scroll_into_view_in("score-scroll", row);
    }
    true
}
