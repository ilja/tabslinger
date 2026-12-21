//! What the command palette lists: the actions, and the places, themes and files of the
//! moment.

use std::path::PathBuf;

use crate::app_settings::ThemeChoice;
use crate::app_state::AppState;
use crate::shell::actions::{ACTIONS, Run};
use crate::shell::strip::section_spans;

/// What choosing an entry does.
#[derive(Debug, Clone)]
pub enum Choice {
    Run(Run),
    Bar(usize),
    Track(usize),
    Appearance(ThemeChoice),
    /// Use the named theme, in its light or dark mode.
    Theme {
        dark: bool,
        name: String,
    },
    Recent(PathBuf),
}

#[derive(Debug, Clone)]
pub struct Entry {
    /// Stays the same from one opening to the next, to remember what was used.
    pub id: String,
    pub label: String,
    pub keys: &'static str,
    /// Why it cannot run now.
    pub blocked: Option<String>,
    pub choice: Choice,
}

impl Entry {
    fn new(id: String, label: String, choice: Choice) -> Self {
        Self {
            id,
            label,
            keys: "",
            blocked: None,
            choice,
        }
    }
}

/// The action that opens the palette is not listed in it.
const PALETTE_ID: &str = "command-palette";

pub fn entries(state: &AppState) -> Vec<Entry> {
    let facts = state.facts();
    let actions = ACTIONS
        .iter()
        .filter(|action| action.id != PALETTE_ID)
        .map(|action| Entry {
            id: action.id.to_string(),
            label: action.label.to_string(),
            keys: action.keys,
            blocked: action.blocked(&facts),
            choice: Choice::Run(action.run.clone()),
        });
    actions
        .chain(sections(state))
        .chain(tracks(state))
        .chain(themes(state))
        .chain(recent_files(state))
        .collect()
}

fn sections(state: &AppState) -> impl Iterator<Item = Entry> {
    section_spans(&state.strip.bars).into_iter().map(|span| {
        let label = format!("Go to {} {}", span.letter, span.name);
        Entry::new(
            format!("section:{}", span.name),
            label,
            Choice::Bar(span.bars.start),
        )
    })
}

fn tracks(state: &AppState) -> impl Iterator<Item = Entry> {
    let tracks = &state.open.document().song().tracks;
    let several = tracks.len() > 1;
    tracks
        .iter()
        .enumerate()
        .filter(move |_| several)
        .map(|(index, track)| {
            Entry::new(
                format!("track:{}", track.name),
                format!("Go to track {}", track.name),
                Choice::Track(index),
            )
        })
}

fn themes(state: &AppState) -> impl Iterator<Item = Entry> {
    let appearance = ThemeChoice::ALL.into_iter().map(|choice| {
        let label = format!("Appearance: {}", choice.label());
        Entry::new(label.clone(), label, Choice::Appearance(choice))
    });
    let light = state.themes.light_themes().into_iter().map(|t| (false, t));
    let dark = state.themes.dark_themes().into_iter().map(|t| (true, t));
    let themes = light.chain(dark).map(|(dark, theme)| {
        let name = theme.name.clone();
        Entry::new(
            format!("theme:{name}"),
            format!("Theme: {name}"),
            Choice::Theme { dark, name },
        )
    });
    appearance.chain(themes)
}

fn recent_files(state: &AppState) -> impl Iterator<Item = Entry> {
    state.files.recent.existing().into_iter().map(|path| {
        let name = path.file_name().unwrap_or(path.as_os_str());
        let label = format!("Open Recent: {}", name.to_string_lossy());
        Entry::new(
            format!("recent:{}", path.display()),
            label,
            Choice::Recent(path),
        )
    })
}
