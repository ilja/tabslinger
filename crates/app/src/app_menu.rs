//! TabSlinger's own menu items. `set_menu` replaces every custom item, so they are all built
//! here.

use std::path::{Path, PathBuf};

use rune::{MenuItem, Shortcut, Tx};
use tabslinger_core::Pending;

use crate::app_settings::ThemeChoice;
use crate::app_state::AppState;

const SETTINGS_SHORTCUT: &str = "mod+,";
const SONG_SETTINGS_SHORTCUT: &str = "mod+shift+,";

/// Every custom item, menu by menu. `recent` are the files to offer under
/// Open Recent.
pub fn app_menu_items(
    allow_agent_edits: bool,
    theme: ThemeChoice,
    recent: &[PathBuf],
) -> Vec<MenuItem<AppState>> {
    let mut items = vec![settings_item()];
    items.extend(file_items(recent));
    items.extend(song_items());
    items.push(appearance_menu(theme));
    items.extend(crate::shell::zoom_menu_items());
    items.push(agent_edits_item(allow_agent_edits));
    items
}

fn song_items() -> [MenuItem<AppState>; 2] {
    let shortcut: Shortcut = SONG_SETTINGS_SHORTCUT.parse().expect("a valid shortcut");
    [
        MenuItem::new("Song Settings…", |state: &mut AppState, _| {
            state.show_song_settings();
        })
        .id("song-settings")
        .menu("Song")
        .key_equivalent(shortcut),
        MenuItem::new("Bar Settings…", |state: &mut AppState, _| {
            state.show_bar_settings();
        })
        .id("bar-settings")
        .menu("Song"),
    ]
}

fn file_items(recent: &[PathBuf]) -> [MenuItem<AppState>; 6] {
    [
        file_item("New", "file-new", "mod+n", |state, tx| {
            state.request(Pending::NewSong, tx);
        }),
        file_item("Open…", "file-open", "mod+o", |state, tx| {
            state.request(Pending::Browse, tx);
        }),
        recent_menu(recent),
        MenuItem::separator().menu("File"),
        file_item("Save", "file-save", "mod+s", AppState::save),
        file_item("Save As…", "file-save-as", "mod+shift+s", AppState::save_as),
    ]
}

fn file_item(
    title: &str,
    id: &str,
    shortcut: &str,
    action: fn(&mut AppState, &mut Tx),
) -> MenuItem<AppState> {
    let shortcut: Shortcut = shortcut.parse().expect("a valid shortcut");
    MenuItem::new(title, action)
        .id(id)
        .menu("File")
        .key_equivalent(shortcut)
}

fn recent_menu(recent: &[PathBuf]) -> MenuItem<AppState> {
    let mut items: Vec<MenuItem<AppState>> = recent
        .iter()
        .enumerate()
        .map(|(index, path)| recent_item(index, path))
        .collect();
    if !items.is_empty() {
        items.push(MenuItem::separator());
    }
    items.push(
        MenuItem::new("Clear Menu", |state: &mut AppState, _| state.clear_recent())
            .id("recent-clear")
            .enabled(!recent.is_empty()),
    );
    MenuItem::submenu("Open Recent", items)
        .id("file-recent")
        .menu("File")
}

fn recent_item(index: usize, path: &Path) -> MenuItem<AppState> {
    let name = path.file_name().unwrap_or(path.as_os_str());
    let path = path.to_path_buf();
    MenuItem::with_action(name.to_string_lossy(), move |state: &mut AppState, tx| {
        state.request(Pending::OpenFile(path.clone()), tx);
    })
    .id(format!("recent-{index}"))
}

fn settings_item() -> MenuItem<AppState> {
    let shortcut: Shortcut = SETTINGS_SHORTCUT.parse().expect("a valid shortcut");
    MenuItem::new("Settings…", |state: &mut AppState, _| {
        state.settings_dialog.show();
    })
    .id("settings")
    .key_equivalent(shortcut)
}

fn appearance_menu(current: ThemeChoice) -> MenuItem<AppState> {
    let choices = ThemeChoice::ALL.map(|choice| {
        MenuItem::with_action(choice.label(), move |state: &mut AppState, _| {
            state.change_settings(|settings| settings.theme = choice);
        })
        .id(format!("appearance-{}", choice.label()))
        .checked(choice == current)
    });
    MenuItem::submenu("Appearance", choices).menu("View")
}

fn agent_edits_item(allowed: bool) -> MenuItem<AppState> {
    MenuItem::new("Allow Agent Edits", |state: &mut AppState, _| {
        state.toggle_agent_edits();
    })
    .menu("Edit")
    .id("allow-agent-edits")
    .checked(allowed)
}
