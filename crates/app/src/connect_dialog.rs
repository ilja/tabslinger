//! The Connect an Agent dialog: the setup texts, and whether an agent is there.

use rune::{El, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, SegmentedControl, Switch};
use tabslinger_mcp::{SetupChoice, passing_place};
use tabslinger_ui::{SPACE_8, SPACE_12};

use crate::app_state::AppState;

const DIALOG_WIDTH: f32 = 560.0;

/// The open dialog.
#[derive(Debug)]
pub struct ConnectDialog {
    pub choice: SetupChoice,
    /// The text shown now is on the clipboard.
    pub copied: bool,
    /// Where this executable is.
    pub path: String,
}

/// What the app knows about agents.
#[derive(Debug, Default)]
pub struct AgentAccess {
    /// Why no agent can connect.
    pub failure: Option<String>,
    /// The client name of each connected agent; empty when it gave none.
    pub clients: Vec<String>,
}

impl AgentAccess {
    fn status(&self) -> String {
        if let Some(reason) = &self.failure {
            return format!("Agents cannot connect: {reason}");
        }
        if self.clients.is_empty() {
            return "No agent is connected yet.".into();
        }
        let mut names: Vec<&str> = self
            .clients
            .iter()
            .map(|name| match name.as_str() {
                "" => "an agent",
                name => name,
            })
            .collect();
        names.sort_unstable();
        names.dedup();
        format!("Connected: {}.", names.join(", "))
    }
}

/// Linux marks the path of a binary that was replaced while it runs.
fn shown_path(mut path: String) -> String {
    if let Some(replaced) = path.strip_suffix(" (deleted)") {
        path.truncate(replaced.len());
    }
    path
}

impl AppState {
    /// Open the dialog, in place of the settings or a popup. Other dialogs keep the window.
    pub fn show_connect_agent(&mut self) {
        if self.song_dialogs.is_open()
            || self.files.blocks_keys()
            || self.export.open
            || self.pdf_dialog
        {
            return;
        }
        self.apply_lens_or_report();
        self.popup = None;
        self.settings_dialog.close();
        let path = std::env::current_exe()
            .map(|path| shown_path(path.to_string_lossy().into_owned()))
            .unwrap_or_else(|_| "tabslinger".into());
        self.connect_dialog = Some(ConnectDialog {
            choice: SetupChoice::Prompt,
            copied: false,
            path,
        });
    }

    fn choose_setup(&mut self, choice: SetupChoice) {
        if let Some(dialog) = &mut self.connect_dialog {
            dialog.choice = choice;
            dialog.copied = false;
        }
    }

    fn copy_setup(&mut self, tx: &mut Tx) {
        let Some(dialog) = &self.connect_dialog else {
            return;
        };
        let choice = dialog.choice;
        tx.copy_then(
            choice.text(&dialog.path),
            move |state: &mut AppState, result, _| {
                if let Some(dialog) = &mut state.connect_dialog {
                    dialog.copied = result.is_ok() && dialog.choice == choice;
                }
            },
        );
    }
}

/// Mount the dialog, when open, into `layer`.
pub fn connect_dialog_view(state: &AppState, layer: &mut Vec<El>) {
    let Some(dialog) = &state.connect_dialog else {
        return;
    };
    let kit = state.appearance.kit();
    let mut body = col()
        .w_full()
        .gap(SPACE_12)
        .child(line(
            kit,
            "An agent can read and edit the open song while you watch, and Undo takes its \
             changes back too.",
        ))
        .child(choices(dialog, kit));
    if let Some(place) = passing_place(&dialog.path) {
        let warning = format!(
            "TabSlinger runs from {place}, so this path will not last. {}",
            if cfg!(target_os = "macos") {
                "Move it to Applications first."
            } else {
                "Install it first."
            }
        );
        body.push_child(line(kit, &warning).color(kit.c.warning.fg));
    }
    let status_color = if state.agent_access.failure.is_some() {
        kit.c.danger.fg
    } else {
        kit.c.text_base
    };
    let body = body
        .child(setup_block(dialog, kit))
        .child(copy_button(dialog, kit))
        .child(
            line(kit, &state.agent_access.status())
                .key("connect-status")
                .color(status_color),
        )
        .child(agent_switch(state, kit))
        .child(
            line(
                kit,
                "After the setup, keep TabSlinger open and start a new agent session.",
            )
            .color(kit.c.text_muted),
        );
    Dialog::new("connect-agent", "Connect an Agent")
        .open(true)
        .width(DIALOG_WIDTH)
        .fit()
        .body_padded(true)
        // Without it, the selected choice has the focus, so the arrows choose at once.
        .close_button(false)
        .child(body)
        .footer(done_button(kit))
        .on_close(|state: &mut AppState| state.connect_dialog = None)
        .build(kit, layer);
}

fn done_button(kit: &Kit) -> El {
    Button::new("Done")
        .on_press(|state: &mut AppState, _: &mut Tx| state.connect_dialog = None)
        .build(kit)
        .key("connect-done")
        .default_button()
}

fn line(kit: &Kit, value: &str) -> El {
    text(value.to_owned())
        .font(kit.ty.ui)
        .color(kit.c.text_base)
        .wrap()
        .w_full()
}

fn choices(dialog: &ConnectDialog, kit: &Kit) -> El {
    let selected = SetupChoice::ALL
        .iter()
        .position(|&choice| choice == dialog.choice);
    SegmentedControl::new(&SetupChoice::ALL.map(SetupChoice::label), selected)
        .label("Set up with")
        .fit()
        .on_pick(|state: &mut AppState, index: usize, _: &mut Tx| {
            if let Some(&choice) = SetupChoice::ALL.get(index) {
                state.choose_setup(choice);
            }
        })
        .build(kit)
}

/// The text to copy, which can also be selected by hand.
fn setup_block(dialog: &ConnectDialog, kit: &Kit) -> El {
    col()
        .w_full()
        .px(SPACE_12)
        .py(SPACE_12)
        .fill(kit.c.page)
        .radius(SPACE_8)
        .child(
            text(dialog.choice.text(&dialog.path))
                .key("connect-text")
                .font(kit.ty.small.mono())
                .color(kit.c.text_base)
                .selectable(true)
                .wrap()
                .w_full(),
        )
}

fn copy_button(dialog: &ConnectDialog, kit: &Kit) -> El {
    let label = if dialog.copied { "Copied" } else { "Copy" };
    let button = Button::new(label)
        .variant(ButtonVariant::Contrast)
        .on_press(|state: &mut AppState, tx: &mut Tx| state.copy_setup(tx))
        .build(kit)
        .key("connect-copy");
    row().child(button)
}

fn agent_switch(state: &AppState, kit: &Kit) -> El {
    Switch::new(state.allow_agent_edits)
        .label("Allow agent edits")
        .on_toggle(|state: &mut AppState| state.toggle_agent_edits())
        .build(kit)
}

#[cfg(test)]
mod tests;
