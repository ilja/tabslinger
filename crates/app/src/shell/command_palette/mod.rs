//! The command palette (⌘P): type part of a name, Return runs it.

mod entries;
mod rank;
mod view;

use rune::prefs::PrefsError;
use rune::{TextEdit, Tx};
use tabslinger_core::Pending;

use crate::app_state::AppState;
use crate::shell::Popup;

pub use entries::{Choice, Entry, entries};
pub use view::command_palette;

const RECENT_KEY: &str = "recent_commands";
/// How many used commands are remembered.
const RECENT: usize = 8;

/// The open palette: what it can run and which line is chosen.
#[derive(Debug, Clone)]
pub struct CommandSearch {
    pub entries: Vec<Entry>,
    pub selected: usize,
}

impl CommandSearch {
    /// The entries that `query` names, best first. A typed bar number that the song has
    /// comes before them all.
    pub fn matches(&self, query: &str, recent: &[String], bars: usize) -> Vec<Entry> {
        let labels: Vec<&str> = self.entries.iter().map(|entry| &*entry.label).collect();
        let recent: Vec<usize> = recent
            .iter()
            .filter_map(|id| self.entries.iter().position(|entry| entry.id == *id))
            .collect();
        let bar = rank::typed_bar(query).filter(|bar| (1..=bars).contains(bar));
        let bar = bar.map(|number| Entry {
            id: format!("bar:{number}"),
            label: format!("Go to bar {number}"),
            keys: "",
            blocked: None,
            choice: Choice::Bar(number - 1),
        });
        let ranked = rank::rank(query, &labels, &recent);
        bar.into_iter()
            .chain(ranked.into_iter().map(|index| self.entries[index].clone()))
            .collect()
    }
}

impl AppState {
    /// Open the palette, or close it when it is up.
    pub fn toggle_commands(&mut self) {
        if matches!(self.popup, Some(Popup::Commands(_))) {
            self.close_popup();
            return;
        }
        self.command_query = TextEdit::default();
        let search = CommandSearch {
            entries: entries(self),
            selected: 0,
        };
        self.show_popup(Popup::Commands(search));
    }

    /// The open palette's lines and the chosen one.
    pub fn command_matches(&self) -> Option<(Vec<Entry>, usize)> {
        let Some(Popup::Commands(search)) = &self.popup else {
            return None;
        };
        let bars = self.open.document().song().bars.len();
        let found = search.matches(&self.command_query.text, &self.recent_commands(), bars);
        let selected = search.selected.min(found.len().saturating_sub(1));
        Some((found, selected))
    }

    /// Choose the line after or before the chosen one and keep it in view.
    pub fn move_command(&mut self, down: bool, tx: &mut Tx) {
        let Some((found, selected)) = self.command_matches() else {
            return;
        };
        let next = if down {
            (selected + 1).min(found.len().saturating_sub(1))
        } else {
            selected.saturating_sub(1)
        };
        if let Some(Popup::Commands(search)) = &mut self.popup {
            search.selected = next;
        }
        if let Some(entry) = found.get(next) {
            tx.scroll_into_view_in(view::LIST_KEY, view::row_key(entry));
        }
    }

    /// Close the palette and run `entry`; a blocked one only says why.
    pub fn run_command(&mut self, entry: &Entry, tx: &mut Tx) {
        self.close_popup();
        if let Some(reason) = &entry.blocked {
            self.report(Some(reason.clone()), tx);
            return;
        }
        self.remember_command(&entry.id);
        match &entry.choice {
            Choice::Run(run) => self.run_action(run, tx),
            Choice::Bar(bar) => self.go_to_bar(*bar, tx),
            Choice::Track(track) => self.go_to_track(*track, tx),
            Choice::Appearance(choice) => {
                self.change_settings(|settings| settings.theme = *choice);
            }
            Choice::Theme { dark, name } => self.use_theme(*dark, name),
            Choice::Recent(path) => self.request(Pending::OpenFile(path.clone()), tx),
        }
    }

    /// Run the chosen line.
    pub fn run_chosen_command(&mut self, tx: &mut Tx) {
        if let Some((found, selected)) = self.command_matches()
            && let Some(entry) = found.get(selected)
        {
            self.run_command(entry, tx);
        }
    }

    fn use_theme(&mut self, dark: bool, name: &str) {
        self.change_settings(|settings| {
            if dark {
                settings.theme = crate::app_settings::ThemeChoice::Dark;
                name.clone_into(&mut settings.dark_theme);
            } else {
                settings.theme = crate::app_settings::ThemeChoice::Light;
                name.clone_into(&mut settings.light_theme);
            }
        });
    }

    fn recent_commands(&self) -> Vec<String> {
        self.prefs.get(RECENT_KEY).unwrap_or_default()
    }

    fn remember_command(&mut self, id: &str) {
        let mut recent = self.recent_commands();
        recent.retain(|used| used != id);
        recent.insert(0, id.to_string());
        recent.truncate(RECENT);
        let _: Result<(), PrefsError> = self.prefs.set(RECENT_KEY, &recent);
    }
}
