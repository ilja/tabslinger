//! X: muting strings and giving them their frets back.

use crate::editor::{EditError, EditorSession, KeyEffect};
use crate::{Command, Fret, NoteInput, NotePosition, SetNote, WriteBeat};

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
            self.muted.retain(|&(known, _)| known != at);
            self.muted.push((at, fret));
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
        self.apply_commands("Dead note", &[command])
    }

    /// The fret the note at `at` had before X muted it, else the open string.
    fn muted_fret(&self, at: NotePosition) -> u8 {
        self.muted
            .iter()
            .find(|&&(known, _)| known == at)
            .map_or(0, |&(_, fret)| fret)
    }
}
