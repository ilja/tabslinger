//! What the track picker and the Track menu do.

use rune::{TextEdit, Tx};
use tabslinger_core::{
    AddTrack, Author, Command, Cursor, DeleteTrack, DuplicateTrack, KeepOnRetune, MixChange,
    MoveTrack, SetTrack, SetVoicesEnabled, Tuning, Volume,
};

use crate::app_state::AppState;
use crate::shell::Popup;

pub const RENAME_KEY: &str = "track-rename";

impl AppState {
    pub fn show_tracks(&mut self) {
        self.show_popup(Popup::Tracks { renaming: None });
    }

    /// Add an empty track with standard tuning after the last one, and go to it.
    pub fn add_track(&mut self, tx: &mut Tx) {
        let count = self.open.document().song().tracks.len();
        let command = Command::AddTrack(AddTrack {
            name: format!("Track {}", count + 1),
            instrument: String::new(),
            tuning: Tuning::STANDARD,
            capo: 0,
            at: None,
        });
        if self.edit_tracks("Add track", &command, tx) {
            self.go_to_track(count, tx);
        }
    }

    /// Copy track `index` with its notes after it, and go to the copy.
    pub fn duplicate_track(&mut self, index: usize, tx: &mut Tx) {
        let command = Command::DuplicateTrack(DuplicateTrack {
            track: number(index),
        });
        if self.edit_tracks("Duplicate track", &command, tx) {
            self.go_to_track(index + 1, tx);
        }
    }

    /// Show the picker with the name of track `index` ready to type over.
    pub fn rename_track(&mut self, index: usize, tx: &mut Tx) {
        let Some(track) = self.open.document().song().tracks.get(index) else {
            return;
        };
        self.track_name_edit = TextEdit::new(&track.name);
        let renaming = self
            .open
            .document()
            .track_id(index)
            .map(|track| (self.open.id(), track));
        self.show_popup(Popup::Tracks { renaming });
        tx.focus_when_shown(RENAME_KEY, false);
    }

    /// Take the typed name. An empty or unchanged name leaves the track as it is.
    pub fn commit_rename(&mut self, tx: &mut Tx) {
        let Some(Popup::Tracks { renaming }) = &mut self.popup else {
            return;
        };
        let Some((document, track)) = renaming.take() else {
            return;
        };
        // The track is gone, or another song is open: the name is for neither.
        let found = (document == self.open.id())
            .then(|| self.open.document().track_index(track))
            .flatten();
        let Some(index) = found else {
            return;
        };
        let name = self.track_name_edit.text.trim().to_string();
        let unchanged = self
            .open
            .document()
            .song()
            .tracks
            .get(index)
            .is_none_or(|track| track.name == name);
        if name.is_empty() || unchanged {
            return;
        }
        let command = Command::SetTrack(SetTrack {
            track: number(index),
            name: Some(name),
            instrument: None,
            tuning: None,
            capo: None,
            keep: KeepOnRetune::default(),
            mix: MixChange::default(),
        });
        self.edit_tracks("Rename track", &command, tx);
    }

    pub fn cancel_rename(&mut self) {
        if let Some(Popup::Tracks { renaming }) = &mut self.popup {
            *renaming = None;
        }
    }

    /// Move track `index` one place up or down.
    pub fn move_track(&mut self, index: usize, down: bool, tx: &mut Tx) {
        let to = if down {
            Some(index + 1)
        } else {
            index.checked_sub(1)
        };
        let Some(to) = to.filter(|&to| to < self.open.document().song().tracks.len()) else {
            return;
        };
        let command = Command::MoveTrack(MoveTrack {
            track: number(index),
            to: number(to),
        });
        self.edit_tracks("Move track", &command, tx);
    }

    /// Turn mute, solo or the volume of track `index`, which sounds at once.
    pub fn set_track_mix(&mut self, index: usize, mix: MixChange, tx: &mut Tx) {
        let label = match mix {
            MixChange { muted: Some(_), .. } => "Mute track",
            MixChange { solo: Some(_), .. } => "Solo track",
            _ => "Change track volume",
        };
        let command = Command::SetTrack(SetTrack {
            track: number(index),
            name: None,
            instrument: None,
            tuning: None,
            capo: None,
            keep: KeepOnRetune::default(),
            mix,
        });
        self.edit_tracks(label, &command, tx);
    }

    /// The volume slider of track `index`: the knob follows the drag, and letting go sets the
    /// volume as one step.
    pub fn drag_track_volume(&mut self, index: usize, value: f32, done: bool, tx: &mut Tx) {
        let Some(volume) = Volume::new(value.round() as u8) else {
            return;
        };
        self.volume_drag = (!done).then_some((index, volume.get()));
        let tracks = &self.open.document().song().tracks;
        let unchanged = tracks.get(index).is_none_or(|t| t.mix.volume == volume);
        if done && !unchanged {
            let mix = MixChange {
                volume: Some(volume),
                ..MixChange::default()
            };
            self.set_track_mix(index, mix, tx);
        }
    }

    /// Remove track `index`; undo brings it back.
    pub fn delete_track(&mut self, index: usize, tx: &mut Tx) {
        let current = self.open.session().cursor().track;
        let command = Command::DeleteTrack(DeleteTrack {
            track: number(index),
        });
        if self.edit_tracks("Delete track", &command, tx) && index == current {
            let last = self.open.document().song().tracks.len() - 1;
            self.go_to_track(index.min(last), tx);
        }
    }

    /// Put the cursor on track `index`, in the same bar and on the same string.
    pub fn go_to_track(&mut self, index: usize, tx: &mut Tx) {
        self.place_cursor(Cursor {
            track: index,
            ..self.open.session().cursor()
        });
        self.reveal_cursor(tx);
    }

    pub fn toggle_voices(&mut self, tx: &mut Tx) {
        let enabled = !self.open.document().song().voices_enabled;
        let command = Command::SetVoicesEnabled(SetVoicesEnabled { enabled });
        let label = if enabled {
            "Enable multiple voices"
        } else {
            "Disable multiple voices"
        };
        self.edit_tracks(label, &command, tx);
    }

    /// Run one command as the user's step and report what went wrong.
    fn edit_tracks(&mut self, label: &str, command: &Command, tx: &mut Tx) -> bool {
        if self.has_modal() {
            return false;
        }
        self.apply_lens_or_report();
        let result = self
            .open
            .session_mut()
            .edit_document(|document| document.apply(Author::User, label, command));
        let error = result.err().map(|error| error.to_string());
        let done = error.is_none();
        self.report(error, tx);
        self.refresh_score();
        done
    }
}

/// A track number as commands count it, from 1.
fn number(index: usize) -> u32 {
    u32::try_from(index).expect("track index fits u32") + 1
}
