//! A short sound of the note just typed, in the sound its track has there.

use tabslinger_core::{Cursor, EditorKey, Fret, Note};
use tabslinger_sound::{Command, Pick, PickStyle, PreviewGuitars, amp_sound};

use crate::app_state::AppState;

/// A plain note at mezzo-forte.
const VELOCITY: f64 = 0.75;

/// Where a key is about to type, and what stands there.
pub struct Before {
    place: Cursor,
    notes: Vec<Note>,
}

impl AppState {
    /// Call before a key press; None when the key types no note to hear.
    pub(crate) fn listen_for(&self, key: EditorKey) -> Option<Before> {
        let types =
            matches!(key, EditorKey::Digit(_)) || (self.settings.string_keys && key.moves_string());
        if !(self.settings.sound_typing && types) {
            return None;
        }
        let place = self.open.session().cursor();
        Some(Before {
            place,
            notes: self.open.session().notes_at(place),
        })
    }

    /// Call after the press: sounds the note it put there.
    pub(crate) fn hear(&mut self, before: Option<Before>) {
        let Some(before) = before else {
            return;
        };
        let session = self.open.session();
        let Some(note) = session.typed_note(before.place, &before.notes) else {
            return;
        };
        let Fret::Number(_) = note.fret else {
            return;
        };
        let track = &session.document().song().tracks[before.place.track];
        let Some(midi) = track.sounding_tuning().sounding_midi(note) else {
            return;
        };
        let written = track.sound_at(before.place.bar, before.place.pos);
        // No device: typing goes on in silence, and play will say why.
        if self.open_line().is_err() {
            return;
        }
        let Some(rate) = self.player.line.as_ref().map(super::Line::rate) else {
            return;
        };
        let guitars =
            (!self.player.has_preview_guitars).then(|| Box::new(PreviewGuitars::new(rate)));
        self.player.has_preview_guitars = true;
        self.player.send(Command::Preview {
            guitars,
            sound: amp_sound(written),
            string: usize::from(note.string) - 1,
            pick: Pick {
                pitch: f64::from(midi),
                velocity: VELOCITY,
                mute: 0.0,
                style: PickStyle::Pick,
                dead: false,
                harmonic: None,
            },
        });
    }
}
