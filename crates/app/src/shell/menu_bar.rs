//! The menu bar drawn in the window, where the platform does not show the menus itself.

use rune::{Cx, El};

use crate::app_state::AppState;
use crate::shell::menu_items;

/// None on the Mac, and wherever the window has a native menu bar.
pub fn menu_bar(state: &AppState, cx: &Cx<AppState>, layer: &mut Vec<El>) -> Option<El> {
    if cfg!(target_os = "macos") || cx.has_native_menubar() {
        return None;
    }
    let items = menu_items(state.menu_state(), &state.files.recent.existing());
    let kit = state.appearance.kit();
    rune_kit::native_menu_bar(
        "menu-bar",
        &items,
        &state.menubar,
        |s: &mut AppState| &mut s.menubar,
        cx,
        kit,
        layer,
    )
}
