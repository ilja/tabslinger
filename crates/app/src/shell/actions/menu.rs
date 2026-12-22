//! The native menus, built from the actions. `set_menu` replaces every custom item, so they are
//! all built here.

use std::path::{Path, PathBuf};

use rune::{KeyPlatform, MenuItem, Shortcut};
use tabslinger_core::Pending;

use super::{Action, Run, SongPlace, actions_on};
use crate::app_settings::{Listening, ThemeChoice};
use crate::app_state::AppState;
use crate::shell::Popup;
use crate::shell::course::BarCourse;

/// The custom menus in the order the menu bar lists them.
const MENUS: [&str; 9] = [
    "File", "Edit", "Song", "Track", "Bar", "Note", "Play", "View", "Help",
];
/// Actions that start a new group of items in their menu.
const AFTER_SEPARATOR: [&str; 14] = [
    "swing-straight",
    "delete",
    "hear-as-written",
    "insert-time",
    "bar-settings",
    "file-save",
    "export-audio",
    "quit",
    "previous-track",
    "track-settings",
    "loop",
    "faster",
    "volume-up",
    "follow-playhead",
];

/// What the menus show as checked or dimmed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuState {
    pub allow_agent_edits: bool,
    pub theme: ThemeChoice,
    pub place: SongPlace,
    pub bar: BarCourse,
    pub looping: bool,
    pub metronome: bool,
    pub count_in: bool,
    pub follow_playhead: bool,
    pub listening: Listening,
}

impl MenuState {
    /// The checkmark of an action that has one.
    fn checks(self, action: &Action) -> Option<bool> {
        if let Run::Course(mark) = action.run {
            return Some(self.bar.holds(mark));
        }
        match &*action.id {
            "allow-agent-edits" => Some(self.allow_agent_edits),
            "enable-voices" => Some(self.place.voices_enabled),
            "loop" => Some(self.looping),
            "metronome" => Some(self.metronome),
            "count-in" => Some(self.count_in),
            "follow-playhead" => Some(self.follow_playhead),
            "hear-as-written" => Some(self.listening == Listening::AsWritten),
            "hear-clean" => Some(self.listening == Listening::Clean),
            "hear-distorted" => Some(self.listening == Listening::Distorted),
            _ => None,
        }
    }
}

/// Every custom item, menu by menu. `recent` are the files to offer under Open Recent.
pub fn menu_items(state: MenuState, recent: &[PathBuf]) -> Vec<MenuItem<AppState>> {
    menu_items_on(KeyPlatform::current(), state, recent)
}

/// The items `platform` shows.
pub(super) fn menu_items_on(
    platform: KeyPlatform,
    state: MenuState,
    recent: &[PathBuf],
) -> Vec<MenuItem<AppState>> {
    let mut items = app_menu(platform, state);
    for menu in MENUS {
        items.extend(menu_of(platform, menu, state, recent));
    }
    items
}

/// The Mac's application menu has Settings and About. Elsewhere they are in Edit and Help.
fn app_menu(platform: KeyPlatform, state: MenuState) -> Vec<MenuItem<AppState>> {
    if platform != KeyPlatform::Mac {
        return Vec::new();
    }
    let about = MenuItem::about("About TabSlinger", |s: &mut AppState, _| {
        s.show_popup(Popup::About);
    });
    vec![about, item(super::action("settings"), state)]
}

fn menu_of(
    platform: KeyPlatform,
    menu: &'static str,
    state: MenuState,
    recent: &[PathBuf],
) -> Vec<MenuItem<AppState>> {
    let mut items = Vec::new();
    if menu == "View" {
        items.push(appearance_menu(state.theme).menu(menu));
    }
    let listed = actions_on(platform).filter_map(|action| {
        let (top, sub) = action.group.menu_on(platform)?;
        let in_app_menu = platform == KeyPlatform::Mac && action.id == "settings";
        (top == menu && !in_app_menu).then_some((sub, action))
    });
    let mut submenu: (Option<&str>, Vec<MenuItem<AppState>>) = (None, Vec::new());
    for (sub, action) in listed {
        if sub != submenu.0 {
            close_submenu(&mut items, &mut submenu, menu);
            submenu.0 = sub;
        }
        let target = if sub.is_some() {
            &mut submenu.1
        } else {
            &mut items
        };
        if AFTER_SEPARATOR.contains(&&*action.id) && !target.is_empty() {
            target.push(MenuItem::separator().menu(menu));
        }
        let entry = item(action, state);
        target.push(if sub.is_some() {
            entry
        } else {
            entry.menu(menu)
        });
        if action.id == "file-open" {
            target.push(recent_menu(recent).menu(menu));
        }
    }
    close_submenu(&mut items, &mut submenu, menu);
    items
}

fn close_submenu(
    items: &mut Vec<MenuItem<AppState>>,
    submenu: &mut (Option<&str>, Vec<MenuItem<AppState>>),
    menu: &str,
) {
    if let Some(title) = submenu.0.take() {
        items.push(MenuItem::submenu(title, std::mem::take(&mut submenu.1)).menu(menu));
    }
}

fn item(action: &'static Action, state: MenuState) -> MenuItem<AppState> {
    let run = action.run.clone();
    let mut item = MenuItem::with_action(action.label.to_string(), move |s: &mut AppState, tx| {
        s.run_action(&run, tx);
    })
    .id(action.id.to_string())
    // Only the rules that do not follow the cursor's note dim an item; the others report in
    // the status bar, as their keys do.
    .enabled(action.rule.blocked_by_song(state.place).is_none());
    if let Some(checked) = state.checks(action) {
        item = item.checked(checked);
    }
    if let Some(accelerator) = action.accelerator {
        let shortcut: Shortcut = accelerator.parse().expect("a valid shortcut");
        item = item.key_equivalent(shortcut);
        // The window handles editor keys itself, after a text field had its turn.
        if action.keys_first || matches!(action.run, Run::Key(_)) {
            item = item.keys_first();
        }
    }
    item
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
    MenuItem::submenu("Open Recent", items).id("file-recent")
}

fn recent_item(index: usize, path: &Path) -> MenuItem<AppState> {
    let name = path.file_name().unwrap_or(path.as_os_str());
    let path = path.to_path_buf();
    MenuItem::with_action(name.to_string_lossy(), move |state: &mut AppState, tx| {
        state.request(Pending::OpenFile(path.clone()), tx);
    })
    .id(format!("recent-{index}"))
}

fn appearance_menu(current: ThemeChoice) -> MenuItem<AppState> {
    let choices = ThemeChoice::ALL.map(|choice| {
        MenuItem::with_action(choice.label(), move |state: &mut AppState, _| {
            state.change_settings(|settings| settings.theme = choice);
        })
        .id(format!("appearance-{}", choice.label()))
        .checked(choice == current)
    });
    MenuItem::submenu("Appearance", choices)
}
