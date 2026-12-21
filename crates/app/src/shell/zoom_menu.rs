//! The zoom items of the View menu.

use rune::{MenuItem, Shortcut};

use crate::app_state::AppState;

pub fn zoom_menu_items() -> [MenuItem<AppState>; 3] {
    [
        item("zoom-in", "Zoom In", "mod+=", AppState::zoom_in),
        item("zoom-out", "Zoom Out", "mod+-", AppState::zoom_out),
        item("zoom-reset", "Actual Size", "mod+0", AppState::zoom_reset),
    ]
}

fn item(id: &str, label: &str, shortcut: &str, run: fn(&mut AppState)) -> MenuItem<AppState> {
    let shortcut: Shortcut = shortcut.parse().expect("a valid shortcut");
    MenuItem::with_action(label, move |state: &mut AppState, _| run(state))
        .menu("View")
        .id(id)
        .key_equivalent(shortcut)
}
