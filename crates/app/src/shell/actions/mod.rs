//! Every command of the app, listed once. Menus, the command palette, the key sheet, the
//! technique palette and the toolbar read their names, keys and groups here.

mod menu;
mod table;
#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::sync::Arc;

use rune::{KeyPlatform, Tx};
use tabslinger_core::{CursorReadout, EditorKey, LensTargets, MAX_TRACKS, technique_status};

use crate::app_state::AppState;
use crate::shell::course::CourseMark;

#[cfg(test)]
use menu::menu_items_on;
pub use menu::{MenuState, menu_items};
use table::{ACTIONS, own_actions};

/// The part of the app an action belongs to: its menu and its heading in the key sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    File,
    /// Undo, redo and select all, which the Mac's own Edit menu already has.
    History,
    Edit,
    Song,
    Track,
    Bar,
    Swing,
    Signs,
    Length,
    Rhythm,
    LeftHand,
    RightHand,
    /// The guitar's volume knob and the wah pedal.
    Controls,
    Fingering,
    Marks,
    Voice,
    Play,
    View,
    Help,
}

impl Group {
    pub fn name(self) -> &'static str {
        match self {
            Self::File => "File",
            Self::History | Self::Edit => "Edit",
            Self::Song => "Song",
            Self::Track => "Track",
            Self::Bar => "Bar",
            Self::Swing => "Swing",
            Self::Signs => "Signs",
            Self::Length => "Note length",
            Self::Rhythm => "Rhythm",
            Self::LeftHand => "Left hand",
            Self::RightHand => "Right hand",
            Self::Controls => "Volume and wah",
            Self::Fingering => "Fingering",
            Self::Marks => "Marks",
            Self::Voice => "Voice",
            Self::Play => "Play",
            Self::View => "View",
            Self::Help => "Help",
        }
    }

    /// The native menu and submenu; None for actions the menu bar does not list.
    pub fn menu_on(self, platform: KeyPlatform) -> Option<(&'static str, Option<&'static str>)> {
        Some(match self {
            Self::History if platform == KeyPlatform::Mac => return None,
            Self::History
            | Self::File
            | Self::Edit
            | Self::Song
            | Self::Track
            | Self::Bar
            | Self::Play
            | Self::View
            | Self::Help => (self.name(), None),
            Self::Swing => ("Bar", Some("Swing")),
            Self::Signs => ("Bar", Some("Signs")),
            Self::Length => ("Note", Some("Length")),
            Self::Rhythm => ("Note", None),
            Self::LeftHand => ("Note", Some("Left Hand")),
            Self::RightHand => ("Note", Some("Right Hand")),
            Self::Controls => ("Note", Some("Volume and Wah")),
            Self::Fingering => ("Note", Some("Fingering")),
            Self::Marks => ("Note", Some("Marks")),
            Self::Voice => ("Note", Some("Voice")),
        })
    }
}

/// What running an action does.
#[derive(Debug, Clone)]
pub enum Run {
    /// The editor key, as the keyboard presses it.
    Key(EditorKey),
    Call(fn(&mut AppState, &mut Tx)),
    /// A mark of the cursor's bar.
    Course(CourseMark),
}

/// When an action can run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    Always,
    /// The technique fits the note or selection.
    Technique,
    Halve,
    Double,
    OnBeat,
    /// There is a track before the current one.
    TrackAbove,
    TrackBelow,
    SeveralTracks,
    RoomForTrack,
    VoicesOn,
    /// The song has a bar to spare.
    SeveralBars,
    CanUndo,
    CanRedo,
    /// The current voice has a beat.
    CanSelectAll,
}

/// What the rules about tracks, voices and the whole song look at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SongPlace {
    /// The current track, from 0, and how many there are.
    pub track: usize,
    pub tracks: usize,
    pub bars: usize,
    pub voices_enabled: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub can_select_all: bool,
}

/// What the rules look at.
#[derive(Debug)]
pub struct Facts {
    pub readout: CursorReadout,
    pub targets: Arc<LensTargets>,
    pub place: SongPlace,
}

impl Rule {
    /// Why the song's tracks or voices rule the action out; None for the other rules.
    fn blocked_by_song(self, place: SongPlace) -> Option<&'static str> {
        let (allowed, reason) = match self {
            Self::TrackAbove => (place.track > 0, "This is the first track"),
            Self::TrackBelow => (place.track + 1 < place.tracks, "This is the last track"),
            Self::SeveralTracks => (place.tracks > 1, "A song keeps at least one track"),
            Self::RoomForTrack => (
                place.tracks < MAX_TRACKS,
                "The song has as many tracks as it can",
            ),
            Self::VoicesOn => (place.voices_enabled, "Enable Multiple Voices first"),
            Self::SeveralBars => (place.bars > 1, "A song keeps at least one bar"),
            Self::CanUndo => (place.can_undo, "Nothing to undo."),
            Self::CanRedo => (place.can_redo, "Nothing to redo."),
            Self::CanSelectAll => (place.can_select_all, "There is no beat to select"),
            Self::Always | Self::Technique | Self::Halve | Self::Double | Self::OnBeat => {
                return None;
            }
        };
        (!allowed).then_some(reason)
    }
}

#[derive(Debug, Clone)]
pub struct Action {
    pub id: Cow<'static, str>,
    pub label: Cow<'static, str>,
    pub group: Group,
    /// The key as the frame draws it, such as "⇧T"; empty without one.
    pub keys: &'static str,
    /// The same key as a menu shortcut, such as "mod+n".
    pub accelerator: Option<&'static str>,
    /// The window handles the menu's shortcut before the menu does, so that a text field can
    /// take the key.
    pub keys_first: bool,
    pub rule: Rule,
    pub run: Run,
}

impl Action {
    /// Why the action cannot run now.
    pub fn blocked(&self, facts: &Facts) -> Option<String> {
        let allowed = |allowed: bool, reason: &str| (!allowed).then(|| reason.to_string());
        match self.rule {
            Rule::Technique => match self.run {
                Run::Key(key) => technique_status(key, &facts.targets)
                    .blocked
                    .map(|reason| reason.to_string()),
                Run::Call(_) | Run::Course(_) => None,
            },
            Rule::Halve => allowed(facts.readout.can_halve(), "No shorter note value"),
            Rule::Double => allowed(facts.readout.can_double(), "No longer note value"),
            Rule::OnBeat => allowed(facts.readout.on_beat, "Put the cursor on a beat"),
            rule => rule.blocked_by_song(facts.place).map(String::from),
        }
    }
}

/// The actions of `platform`: those every platform has, then its own.
pub fn actions_on(platform: KeyPlatform) -> impl Iterator<Item = &'static Action> {
    ACTIONS.iter().chain(own_actions(platform))
}

/// The actions of the platform the app runs on.
pub fn actions() -> impl Iterator<Item = &'static Action> {
    actions_on(KeyPlatform::current())
}

/// The action with `id`.
pub fn action(id: &str) -> &'static Action {
    actions()
        .find(|action| action.id == id)
        .unwrap_or_else(|| panic!("no action {id}"))
}

/// The actions of one group, in table order.
pub fn in_group(group: Group) -> impl Iterator<Item = &'static Action> {
    actions().filter(move |action| action.group == group)
}

impl AppState {
    pub fn song_place(&self) -> SongPlace {
        let session = self.open.session();
        let song = session.document().song();
        SongPlace {
            track: session.cursor().track,
            tracks: song.tracks.len(),
            bars: song.bars.len(),
            voices_enabled: song.voices_enabled,
            can_undo: session.document().can_undo(),
            can_redo: session.document().can_redo(),
            can_select_all: session.has_beats(),
        }
    }

    pub fn facts(&self) -> Facts {
        Facts {
            readout: self.readout(),
            targets: self.open.session().targets(),
            place: self.song_place(),
        }
    }

    /// Run an action from a menu or the command palette. It closes the popup first; a
    /// dialog keeps the song to itself.
    pub fn run_action(&mut self, run: &Run, tx: &mut Tx) {
        self.popup = None;
        match run {
            Run::Key(key) if !self.has_modal() => self.run_key_command(*key, tx),
            Run::Key(_) => {}
            Run::Call(call) => call(self, tx),
            Run::Course(mark) if !self.has_modal() => self.mark_course(*mark),
            Run::Course(_) => {}
        }
    }
}
