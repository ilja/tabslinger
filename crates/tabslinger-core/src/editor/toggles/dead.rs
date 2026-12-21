//! X: muting strings and giving them their frets back.

use crate::editor::{EditError, EditorSession, KeyEffect};
use crate::{
    BarId, Beat, Command, Document, Fraction, Fret, NoteInput, NotePosition, SetNote, TrackId,
    WriteBeat,
};

/// A fret X muted, and where: by track and bar id, so that it follows them.
pub(in crate::editor) struct Muted {
    track: TrackId,
    bar: BarId,
    voice: u32,
    pos: Fraction,
    string: u8,
    fret: u8,
}

impl Muted {
    fn of(document: &Document, at: NotePosition, fret: u8) -> Option<Self> {
        Some(Self {
            track: document.track_id(index(at.beat.track))?,
            bar: document.bar_id(index(at.beat.bar))?,
            voice: at.beat.voice,
            pos: at.beat.pos,
            string: at.string,
            fret,
        })
    }

    fn is_at(&self, other: &Self) -> bool {
        (self.track, self.bar, self.voice, self.pos, self.string)
            == (other.track, other.bar, other.voice, other.pos, other.string)
    }

    /// The beat it was muted on, as `document` has it now.
    fn beat<'a>(&self, document: &'a Document) -> Option<&'a Beat> {
        let track = document.track_index(self.track)?;
        let bar = document.bar_index(self.bar)?;
        let voice = document.song().tracks[track].bars[bar]
            .voices
            .get(index(self.voice))?;
        voice.beats.get(voice.beat_at(self.pos)?)
    }
}

/// The index of a number counted from 1.
fn index(number: u32) -> usize {
    usize::try_from(number.saturating_sub(1)).expect("index fits usize")
}

impl EditorSession {
    /// Mute the strings, or when they are all muted give them their frets back. An empty
    /// string gets a muted note.
    pub(super) fn dead(&mut self) -> Result<KeyEffect, EditError> {
        let notes = self.eligible_notes(|_, _| true);
        if notes.is_empty() {
            return self.write_muted();
        }
        let unmute = notes.iter().all(|note| note.value.fret == Fret::Muted);
        let mut muted = Vec::new();
        let commands: Vec<Command> = notes
            .iter()
            .filter(|note| unmute || note.value.fret != Fret::Muted)
            .map(|note| {
                let at = NotePosition {
                    beat: note.at,
                    string: note.value.string,
                };
                let fret = match note.value.fret {
                    Fret::Number(fret) => {
                        muted.push((at, fret));
                        Fret::Muted
                    }
                    Fret::Muted => Fret::Number(self.muted_fret(at)),
                };
                Command::SetNote(SetNote { at, fret })
            })
            .collect();
        let effect = self.apply_commands("Dead note", &commands)?;
        for (at, fret) in muted {
            if let Some(muted) = Muted::of(&self.document, at, fret) {
                self.muted.retain(|known| !known.is_at(&muted));
                self.muted.push(muted);
            }
        }
        Ok(effect)
    }

    fn write_muted(&mut self) -> Result<KeyEffect, EditError> {
        if self.selection.is_some() {
            return Ok(KeyEffect::Nothing);
        }
        let command = if self.current_beat().is_some() {
            Command::SetNote(SetNote {
                at: self.cursor.note_position(),
                fret: Fret::Muted,
            })
        } else {
            Command::WriteBeat(WriteBeat {
                at: self.cursor.beat_position(),
                value: self.value,
                notes: vec![NoteInput {
                    string: self.cursor.string,
                    fret: Fret::Muted,
                }],
            })
        };
        let at = self.cursor.note_position();
        let effect = self.apply_commands("Dead note", &[command])?;
        // A new muted note has no fret to give back.
        if let Some(place) = Muted::of(&self.document, at, 0) {
            self.muted.retain(|known| !known.is_at(&place));
        }
        Ok(effect)
    }

    /// The fret the note at `at` had before X muted it, else the open string.
    fn muted_fret(&self, at: NotePosition) -> u8 {
        Muted::of(&self.document, at, 0)
            .and_then(|place| self.muted.iter().find(|known| known.is_at(&place)))
            .map_or(0, |known| known.fret)
    }

    /// The beat under each remembered fret.
    pub(in crate::editor) fn muted_beats(&self) -> Vec<Option<Beat>> {
        self.muted
            .iter()
            .map(|muted| muted.beat(&self.document).cloned())
            .collect()
    }

    /// Forget the frets whose beat is no longer as `before` had it: another edit changed it.
    pub(in crate::editor) fn forget_changed_mutes(&mut self, before: &[Option<Beat>]) {
        let now = self.muted_beats();
        let mut unchanged = before.iter().zip(now).map(|(before, now)| *before == now);
        self.muted.retain(|_| unchanged.next().unwrap_or(false));
    }
}
