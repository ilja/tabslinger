//! The "Save changes?" question and the file error message.

use rune::{El, Tx};
use rune_kit::{Button, ButtonVariant, Dialog};
use tabslinger_core::Answer;

use crate::app_state::AppState;

const DIALOG_WIDTH: f32 = 440.0;

/// Mount the question or the error, when there is one, into `layer`.
pub fn file_dialogs_view(state: &AppState, layer: &mut Vec<El>) {
    if state.files.guard.is_asking() {
        unsaved_question(state, layer);
    }
    file_error_message(state, layer);
}

fn unsaved_question(state: &AppState, layer: &mut Vec<El>) {
    let kit = state.appearance.kit();
    let answer = |label: &str, key: &str, answer: Answer| {
        Button::new(label)
            .on_press(move |state: &mut AppState, tx: &mut Tx| state.answer_unsaved(answer, tx))
            .variant(match answer {
                Answer::Save => ButtonVariant::Contrast,
                Answer::Discard => ButtonVariant::Ghost,
                Answer::Cancel => ButtonVariant::Neutral,
            })
            .build(kit)
            .key(key)
    };
    let title = format!("Save changes to “{}”?", state.open.name());
    let footer = rune::row()
        .gap(tabslinger_ui::SPACE_8)
        .child(answer("Don’t Save", "unsaved-discard", Answer::Discard))
        .child(answer("Cancel", "unsaved-cancel", Answer::Cancel))
        .child(
            answer("Save", "unsaved-save", Answer::Save)
                .default_button()
                .autofocus(),
        );
    Dialog::alert("unsaved", title)
        .open(true)
        .width(DIALOG_WIDTH)
        .fit()
        .description("Your changes are lost if you don’t save them.")
        .close_button(false)
        .footer(footer)
        .on_close_tx(|state: &mut AppState, tx: &mut Tx| state.answer_unsaved(Answer::Cancel, tx))
        .build(kit, layer);
}

fn file_error_message(state: &AppState, layer: &mut Vec<El>) {
    let Some(error) = &state.files.error else {
        return;
    };
    let kit = state.appearance.kit();
    let ok = Button::new("OK")
        .variant(ButtonVariant::Contrast)
        .on_press(AppState::dismiss_file_error)
        .build(kit)
        .key("file-error-ok")
        .default_button()
        .autofocus();
    Dialog::alert("file-error", error.title.clone())
        .open(true)
        .width(DIALOG_WIDTH)
        .fit()
        .description(error.reason.clone())
        .close_button(false)
        .footer(ok)
        .on_close(AppState::dismiss_file_error)
        .build(kit, layer);
}
