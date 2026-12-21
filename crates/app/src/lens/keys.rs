//! The keyboard while a lens is open.

use rune::{Key, KeyEvent, Tx};
use tabslinger_core::{EditorKey, LensKey};

use crate::app_state::AppState;

/// Give a key to the open lens. False leaves it to the rest of the app: shortcuts with a
/// command key, and typing in a lens's text field.
pub fn on_key(state: &mut AppState, event: &KeyEvent, tx: &mut Tx) -> bool {
    let mods = event.mods;
    if state.lens.is_none() || mods.cmd || mods.ctrl || mods.alt || mods.logo {
        return false;
    }
    match event.key {
        Key::Escape => state.cancel_lens(),
        Key::Enter => state.finish_lens(tx),
        _ if tx.text_focused() => return false,
        Key::Delete | Key::Backspace if mods.shift => state.drop_in_lens(tx),
        _ => {
            let Some(key) = lens_key(event) else {
                return false;
            };
            state.press_in_lens(key, event, tx);
        }
    }
    true
}

fn lens_key(event: &KeyEvent) -> Option<LensKey> {
    let shift = event.mods.shift;
    let key = match &event.key {
        Key::Left if shift => LensKey::ShiftLeft,
        Key::Right if shift => LensKey::ShiftRight,
        Key::Left => LensKey::Left,
        Key::Right => LensKey::Right,
        Key::Up => LensKey::Up,
        Key::Down => LensKey::Down,
        Key::Tab if shift => LensKey::BackTab,
        Key::Tab => LensKey::Tab,
        Key::Delete | Key::Backspace => LensKey::Delete,
        Key::Text(text) => {
            let mut chars = text.chars();
            let typed = chars.next().filter(|_| chars.next().is_none())?;
            LensKey::Char(typed.to_ascii_lowercase())
        }
        _ => return None,
    };
    Some(key)
}

impl AppState {
    /// The draft takes the key first. Else its own key applies, Delete removes, and another
    /// lens's key moves on to that lens.
    fn press_in_lens(&mut self, key: LensKey, event: &KeyEvent, tx: &mut Tx) {
        let Some(open) = self.lens.as_mut() else {
            return;
        };
        let draft = open.lens.draft_mut();
        if draft.press(key) {
            self.refresh_score();
            return;
        }
        if key == LensKey::Char(draft.own_key()) {
            self.finish_lens(tx);
        } else if key == LensKey::Delete {
            self.drop_in_lens(tx);
        } else if let Some(other @ EditorKey::Lens(_)) = tabslinger_ui::editor_key(event) {
            self.press_key(other, tx);
        }
    }

    /// Apply the draft and say what went wrong.
    pub fn finish_lens(&mut self, tx: &mut Tx) {
        let result = self.apply_lens();
        self.report(result.err().map(|error| error.to_string()), tx);
    }

    /// Remove the technique and say what went wrong.
    pub fn drop_in_lens(&mut self, tx: &mut Tx) {
        let result = self.remove_in_lens();
        self.report(result.err().map(|error| error.to_string()), tx);
    }
}
