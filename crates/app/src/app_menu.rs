//! TabSlinger's own menu items. `set_menu` replaces every custom item, so they are all built
//! here.

use rune::{MenuItem, Shortcut};

use crate::app_settings::ThemeChoice;
use crate::app_state::AppState;

const SETTINGS_SHORTCUT: &str = "mod+,";

/// Every custom item: Settings in the app menu, the appearance choices under View and the agent
/// switch under Edit.
pub fn app_menu_items(allow_agent_edits: bool, theme: ThemeChoice) -> Vec<MenuItem<AppState>> {
    vec![
        settings_item(),
        appearance_menu(theme),
        agent_edits_item(allow_agent_edits),
    ]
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
