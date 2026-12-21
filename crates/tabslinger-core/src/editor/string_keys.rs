//! Typing `10F` writes fret 10 on string 4.

use super::edits::beat_at;
use super::{Cursor, EditError, EditorKey, EditorSession, KeyEffect, LensKind, Toggle};
use crate::{Attack, Author, Command, Fret, NoteInput, SetNote, WriteBeat};

impl EditorSession {
    /// Turn the A S D F G H keys into string keys, or back into their technique meaning.
    pub fn set_string_keys(&mut self, on: bool) {
        self.string_keys = on;
    }

    pub fn string_keys(&self) -> bool {
        self.string_keys
    }

    /// Move the fret just typed when `key` names a string; None when `key` means itself.
    pub(super) fn press_string_key(
        &mut self,
        key: EditorKey,
    ) -> Result<Option<KeyEffect>, EditError> {
        let Some((string, advance)) = string_of(key).filter(|_| self.string_keys) else {
            return Ok(None);
        };
        let (cursor, revision) = (self.cursor, self.document.revision());
        let Some(run) = self
            .digit
            .take_if(|run| run.cursor == cursor && run.revision == revision)
        else {
            return Ok(None);
        };
        // Take the digits back, so that nothing stays on the string they were typed on.
        let steps = self
            .document
            .history()
            .iter()
            .rev()
            .take_while(|step| step.revision > run.start)
            .count();
        let value = self.value;
        let target = Cursor { string, ..cursor };
        let fret = Fret::Number(run.fret);
        let label = format!("Write fret {}", run.fret);
        let outcome = self
            .document
            .replace_newest(steps, Author::User, &label, |song| {
                if beat_at(song, target.beat_position()).is_some() {
                    Command::SetNote(SetNote {
                        at: target.note_position(),
                        fret,
                    })
                } else {
                    Command::WriteBeat(WriteBeat {
                        at: target.beat_position(),
                        value,
                        notes: vec![NoteInput { string, fret }],
                    })
                }
            })?;
        self.selection = None;
        self.normalize_cursor();
        if advance {
            self.move_right()?;
        }
        Ok(Some(KeyEffect::Edited(outcome)))
    }
}

impl EditorKey {
    /// The key moves a just typed fret to a string while string keys are on.
    pub fn moves_string(self) -> bool {
        string_of(self).is_some()
    }
}

/// The string a key stands for after a fret number, and whether the cursor then advances.
fn string_of(key: EditorKey) -> Option<(u8, bool)> {
    let string = match key {
        EditorKey::Toggle(Toggle::Attack(Attack::Tap)) => 1,
        EditorKey::Lens(LensKind::Slide) => 2,
        EditorKey::Lens(LensKind::Dynamic) => 3,
        EditorKey::Lens(LensKind::LeftFinger) => 4,
        EditorKey::Lens(LensKind::Grace) => 5,
        EditorKey::Toggle(Toggle::HammerPull) => 6,
        EditorKey::StringChord(string) => return Some((string, false)),
        EditorKey::Lens(LensKind::RightFinger) => return Some((4, false)),
        _ => return None,
    };
    Some((string, true))
}
