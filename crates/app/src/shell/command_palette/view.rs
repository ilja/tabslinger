//! How the command palette looks.

use rune::{El, Key, KeyEvent, ScrollSpec, Tx};
use rune_kit::{Dialog, Kit, TextInput};
use tabslinger_ui::{
    ChromeColors, KeyCapColors, SPACE_8, SPACE_12, bar_button, frame_text, key_cap,
};

use super::Entry;
use crate::app_state::AppState;
use crate::shell::Popup;

pub(super) const LIST_KEY: &str = "command-list";
const WIDTH: f32 = 560.0;
const LIST_HEIGHT: f32 = 360.0;
const ROW_HEIGHT: f32 = 30.0;
const DIMMED: f32 = 0.5;

pub(super) fn row_key(entry: &Entry) -> String {
    format!("command-{}", entry.id)
}

/// Mount the palette, when open, into `layer`.
pub fn command_palette(state: &AppState, layer: &mut Vec<El>) {
    let Some((found, selected)) = state.command_matches() else {
        return;
    };
    let kit = state.appearance.kit();
    let chrome = state.appearance.chrome();
    let rows = found
        .iter()
        .enumerate()
        .map(|(index, entry)| row(entry, index == selected, kit, chrome));
    let mut list = rune::col()
        .key(LIST_KEY)
        .w_full()
        .h(LIST_HEIGHT)
        .scroll(ScrollSpec::default())
        .children(rows);
    if found.is_empty() {
        list = list.child(
            frame_text("No command has that name", 12.0, 400.0, kit.c.text_muted)
                .px(SPACE_12)
                .py(SPACE_8),
        );
    }
    let body = rune::col()
        .w_full()
        .gap(SPACE_8)
        .child(search_field(state, kit))
        .child(list);
    Dialog::new("commands", "Commands")
        .open(true)
        .width(WIDTH)
        .fit()
        .header(false)
        .body_padded(true)
        .child(body)
        .on_close(AppState::close_popup)
        .build(kit, layer);
}

fn search_field(state: &AppState, kit: &Kit) -> El {
    TextInput::new(&state.command_query)
        .label("Search commands")
        .placeholder("Type a command, a section or a bar number")
        .width(None)
        .large()
        .autofocus()
        .on_edit(|s: &mut AppState| &mut s.command_query)
        .on_change(|s: &mut AppState, _: &mut Tx| {
            if let Some(Popup::Commands(search)) = &mut s.popup {
                search.selected = 0;
            }
        })
        .on_key_preview(|s: &mut AppState, event: &KeyEvent, tx: &mut Tx| {
            match event.key {
                Key::Up => s.move_command(false, tx),
                Key::Down => s.move_command(true, tx),
                Key::Enter => s.run_chosen_command(tx),
                Key::Escape => s.close_popup(),
                _ => return false,
            }
            true
        })
        .build(kit)
        .key("command-search")
}

fn row(entry: &Entry, chosen: bool, kit: &Kit, chrome: &ChromeColors) -> El {
    let chosen_entry = entry.clone();
    let mut row = bar_button(&row_key(entry), &entry.label, kit)
        .w_full()
        .h(ROW_HEIGHT)
        .px(SPACE_12)
        .gap(SPACE_8)
        .items_center()
        .checked(chosen)
        .on_press(move |s: &mut AppState, tx: &mut Tx| s.run_command(&chosen_entry, tx))
        .child(frame_text(entry.label.clone(), 13.0, 500.0, kit.c.text_base).truncate());
    if let Some(reason) = &entry.blocked {
        row = row.child(frame_text(reason.clone(), 11.0, 400.0, kit.c.text_muted).truncate());
    }
    row = row.child(rune::spacer());
    if !entry.keys.is_empty() {
        row = row.child(key_cap(entry.keys, KeyCapColors::of(chrome)));
    }
    if chosen {
        row = row.fill(chrome.selected_fill);
    }
    if entry.blocked.is_some() {
        row = row.opacity(DIMMED);
    }
    row
}
