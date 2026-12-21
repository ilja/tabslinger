//! Routing window key events to the editing session.

use rune::{Key, KeyEvent, Mods, Tx};
use tabslinger_core::EditorKey;

use crate::app_state::AppState;
use crate::shell::Popup;

/// `AppSpec::on_key`: editor keys are consumed, even when they do nothing, except while a
/// text field has focus, and Escape without a selection.
pub fn on_key(state: &mut AppState, event: &KeyEvent, tx: &mut Tx) -> bool {
    // A dialog or a text field takes the keys, not the song. The Edit menu's Undo and Redo
    // arrive here as keys too.
    if frame_takes(state, event, tx) {
        return true;
    }
    if state.has_dialog() {
        // Taken, or the menu's Play / Stop would run behind the dialog.
        return !tx.text_focused() && is_play_stop(event);
    }
    if state.lens.is_some() {
        state.dismiss_status(tx);
        if crate::lens::on_key(state, event, tx) {
            return true;
        }
    }
    if tx.text_focused() {
        return false;
    }
    state.dismiss_status(tx);
    if event.key == Key::Enter && event.mods == Mods::NONE {
        state.return_to_start(tx);
        return true;
    }
    let Some(key) = tabslinger_ui::editor_key(event) else {
        return false;
    };
    if key == EditorKey::ClearSelection && state.open.session().selection().is_none() {
        return false;
    }
    state.press_key(key, tx);
    true
}

/// Space alone pads a bar; with Shift it plays.
fn is_play_stop(event: &KeyEvent) -> bool {
    event.mods == Mods::SHIFT && matches!(&event.key, Key::Text(text) if text == " ")
}

/// The keys of the frame itself: ⌘P and `?` open their popups, Escape closes a popup, and
/// undo and redo reach the song under the track picker, to take a track change back.
fn frame_takes(state: &mut AppState, event: &KeyEvent, tx: &mut Tx) -> bool {
    if state.has_modal() {
        return false;
    }
    if event.is_command('p') && !event.mods.shift {
        state.toggle_commands();
        return true;
    }
    if state.popup.is_some() && event.key == Key::Escape {
        state.close_popup();
        return true;
    }
    if tx.text_focused() {
        return false;
    }
    if matches!(&event.key, Key::Text(text) if text == "?") {
        if matches!(state.popup, Some(Popup::Keys)) {
            state.close_popup();
        } else {
            state.show_popup(Popup::Keys);
        }
        return true;
    }
    if is_play_stop(event) && state.popup.is_none() {
        state.toggle_play();
        return true;
    }
    let picker = matches!(state.popup, Some(Popup::Tracks { renaming: None }));
    let key = tabslinger_ui::editor_key(event);
    let Some(key @ (EditorKey::Undo | EditorKey::Redo)) = key.filter(|_| picker) else {
        return false;
    };
    state.press_key(key, tx);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{App, AppSpec, El, Env, TextEdit};
    use rune_kit::{Kit, TextInput};
    use tabslinger_core::EditorKey;

    struct FieldWindow {
        app: AppState,
        field: TextEdit,
    }

    fn view(state: &FieldWindow, _: &mut rune::Cx<FieldWindow>) -> El {
        TextInput::new(&state.field)
            .on_edit(|state: &mut FieldWindow| &mut state.field)
            .autofocus()
            .build(&Kit::neutral(false))
    }

    #[test]
    fn undo_in_a_text_field_leaves_the_song_alone() {
        let mut app = AppState::blank();
        let _ = app.press(EditorKey::Digit(3));
        let spec = AppSpec::new(
            "Field",
            (400.0, 200.0),
            move || unreachable!("the state is installed below"),
            view,
        );
        let mut field = TextEdit::new("");
        field.focused = true;
        let spec = AppSpec {
            on_key: Some(|state: &mut FieldWindow, event, tx| on_key(&mut state.app, event, tx)),
            ..spec
        };
        let mut rt = App::new(spec)
            .init(move || FieldWindow { app, field })
            .headless_runtime((400.0, 200.0), Env::new(false, 1.0));
        rt.frame(0.0);
        rt.frame(1.0 / 60.0);

        rt.key(KeyEvent {
            key: Key::Command('z'),
            mods: Mods::CMD,
        });
        rt.frame(1.0 / 60.0);

        assert_eq!(rt.state.app.open.document().revision(), 1);
    }

    #[test]
    fn shift_space_behind_a_dialog_is_taken_so_that_the_menu_does_not_play() {
        let shift_space = KeyEvent {
            key: Key::Text(" ".into()),
            mods: Mods::SHIFT,
        };
        let mut rt =
            App::new(crate::app_spec()).headless_runtime((1440.0, 900.0), Env::new(false, 1.0));
        rt.frame(0.0);
        rt.update(move |state, tx| {
            state.show_export();
            assert!(on_key(state, &shift_space, tx));
            state.close_export();
            state.show_popup(Popup::Keys);
            assert!(on_key(state, &shift_space, tx));
            assert!(!state.player.is_running());
        });
    }
}
