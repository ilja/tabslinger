//! The Settings dialog: appearance, theme import and the agent switch.

use rune::{El, KeyPlatform, Tx, col, row, text};
use rune_kit::{
    Button, ButtonVariant, Dialog, Kit, SegmentedControl, Select, SelectAppearance, Switch,
};
use tabslinger_ui::{SPACE_8, SPACE_12, SPACE_16};

use crate::app_settings::ThemeChoice;
use crate::app_state::AppState;
use crate::shell::actions_on;
use crate::theme_import::import_theme_dialog;

const DIALOG_WIDTH: f32 = 440.0;
const LABEL_WIDTH: f32 = 120.0;
const SELECT_WIDTH: f32 = 240.0;
const SELECT_MENU_WIDTH: f32 = 260.0;

#[derive(Debug, Default)]
pub struct SettingsDialogState {
    pub open: bool,
    open_select: Option<ThemeSlot>,
    notice: Option<String>,
    error: Option<String>,
}

/// Which theme name a select sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ThemeSlot {
    Light,
    Dark,
}

impl SettingsDialogState {
    /// Open the dialog with no old messages.
    pub fn show(&mut self) {
        *self = Self {
            open: true,
            ..Self::default()
        };
    }

    pub fn show_notice(&mut self, notice: String) {
        self.notice = Some(notice);
        self.error = None;
    }

    pub fn show_error(&mut self, error: String) {
        self.error = Some(error);
        self.notice = None;
    }

    pub fn close(&mut self) {
        *self = Self::default();
    }
}

/// Mount the dialog, when open, into `layer`.
pub fn settings_dialog_view(state: &AppState, layer: &mut Vec<El>) {
    if !state.settings_dialog.open {
        return;
    }
    let kit = state.appearance.kit();
    let mut select_layer = Vec::new();
    let mut body = col()
        .w_full()
        .gap(SPACE_12)
        .child(field(kit, "Appearance", theme_choice_control(state, kit)))
        .child(field(
            kit,
            "Light theme",
            theme_select(state, ThemeSlot::Light, &mut select_layer),
        ))
        .child(field(
            kit,
            "Dark theme",
            theme_select(state, ThemeSlot::Dark, &mut select_layer),
        ))
        .child(field(kit, "Custom theme", import_button(kit)))
        .child(field(kit, "Typing", string_keys_switch(state, kit)))
        .child(field(kit, "Sound", typing_sound_switch(state, kit)))
        .child(field(kit, "Agents", agent_settings(state, kit)));
    let dialog = &state.settings_dialog;
    if let Some(notice) = &dialog.notice {
        body.push_child(message(kit, notice, state.appearance.chrome().accent_text));
    }
    if let Some(error) = &dialog.error {
        body.push_child(message(kit, error, kit.c.danger.fg));
    }
    Dialog::new("settings", "Settings")
        .open(true)
        .width(DIALOG_WIDTH)
        .fit()
        .body_padded(true)
        .child(body)
        .on_close(|state: &mut AppState| state.settings_dialog.close())
        .build(kit, layer);
    // The open list draws above the dialog.
    layer.append(&mut select_layer);
}

fn field(kit: &Kit, label: &str, control: El) -> El {
    row()
        .w_full()
        .gap(SPACE_16)
        .items_center()
        .child(
            text(label.to_owned())
                .font(kit.ty.ui)
                .color(kit.c.text_muted)
                .w(LABEL_WIDTH),
        )
        .child(row().gap(SPACE_8).child(control))
}

fn message(kit: &Kit, value: &str, color: rune::Color) -> El {
    text(value.to_owned())
        .font(kit.ty.ui)
        .color(color)
        .wrap()
        .w_full()
}

fn theme_choice_control(state: &AppState, kit: &Kit) -> El {
    let selected = ThemeChoice::ALL
        .iter()
        .position(|&choice| choice == state.settings.theme);
    SegmentedControl::new(&ThemeChoice::ALL.map(ThemeChoice::label), selected)
        .label("Appearance")
        .fit()
        .on_pick(|state: &mut AppState, index: usize, _: &mut Tx| {
            if let Some(&choice) = ThemeChoice::ALL.get(index) {
                state.change_settings(|settings| settings.theme = choice);
            }
        })
        .build(kit)
}

/// The select of the light or dark theme, showing the one in use.
fn theme_select(state: &AppState, slot: ThemeSlot, layer: &mut Vec<El>) -> El {
    let dark = slot == ThemeSlot::Dark;
    let (key, label, themes) = match slot {
        ThemeSlot::Light => (
            "settings-light-theme",
            "Light theme",
            state.themes.light_themes(),
        ),
        ThemeSlot::Dark => (
            "settings-dark-theme",
            "Dark theme",
            state.themes.dark_themes(),
        ),
    };
    let names: Vec<&str> = themes.iter().map(|theme| theme.name.as_str()).collect();
    let current = &state
        .themes
        .resolve(
            dark,
            &state.settings.light_theme,
            &state.settings.dark_theme,
        )
        .name;
    Select::new(key, &names)
        .appearance(SelectAppearance::Field)
        .width(SELECT_WIDTH)
        .menu_width(SELECT_MENU_WIDTH)
        .current(Some(current.as_str()))
        .open(state.settings_dialog.open_select == Some(slot))
        .on_toggle(move |state: &mut AppState| {
            let open = &mut state.settings_dialog.open_select;
            *open = (*open != Some(slot)).then_some(slot);
        })
        .on_close(|state: &mut AppState| state.settings_dialog.open_select = None)
        .on_choose(move |state: &mut AppState, name: &str, _: &mut Tx| {
            state.settings_dialog.open_select = None;
            choose_theme(state, slot, name);
        })
        .build(state.appearance.kit(), layer)
        .label(label)
}

fn choose_theme(state: &mut AppState, slot: ThemeSlot, name: &str) {
    state.change_settings(|settings| match slot {
        ThemeSlot::Light => name.clone_into(&mut settings.light_theme),
        ThemeSlot::Dark => name.clone_into(&mut settings.dark_theme),
    });
}

fn import_button(kit: &Kit) -> El {
    Button::new("Import Theme…")
        .variant(ButtonVariant::Outline)
        .on_press(|state: &mut AppState, tx: &mut Tx| import_theme_dialog(state, tx))
        .build(kit)
}

fn string_keys_switch(state: &AppState, kit: &Kit) -> El {
    let switch = Switch::new(state.settings.string_keys)
        .label("String keys (10F)")
        .on_toggle(|state: &mut AppState| {
            state.change_settings(|settings| settings.string_keys = !settings.string_keys);
        })
        .build(kit);
    let explanation = text("After a fret, A S D F G H move it to string 1 to 6.")
        .font(kit.ty.small)
        .color(kit.c.text_muted);
    col().gap(SPACE_8).child(switch).child(explanation)
}

fn typing_sound_switch(state: &AppState, kit: &Kit) -> El {
    Switch::new(state.settings.sound_typing)
        .label("Sound notes while typing")
        .on_toggle(|state: &mut AppState| {
            state.change_settings(|settings| settings.sound_typing = !settings.sound_typing);
        })
        .build(kit)
}

/// The switch, and the way to the setup texts where agents can connect.
fn agent_settings(state: &AppState, kit: &Kit) -> El {
    let settings = col().gap(SPACE_8).child(agent_switch(state, kit));
    if !actions_on(KeyPlatform::current()).any(|action| action.id == "connect-agent") {
        return settings;
    }
    let connect = Button::new("Connect an Agent…")
        .variant(ButtonVariant::Outline)
        .on_press(|state: &mut AppState, _: &mut Tx| state.show_connect_agent())
        .build(kit);
    settings.child(row().child(connect))
}

fn agent_switch(state: &AppState, kit: &Kit) -> El {
    Switch::new(state.allow_agent_edits)
        .label("Allow agent edits")
        .on_toggle(|state: &mut AppState| state.toggle_agent_edits())
        .build(kit)
}
