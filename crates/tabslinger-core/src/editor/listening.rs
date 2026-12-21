//! What the session asks to hear: where play starts, and the note a key just typed.

use super::{Cursor, EditorSession};
use crate::{BeatRef, Fraction, Note};

/// Where play starts, and where it ends for a selection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PlayStart {
    pub from: BeatRef,
    /// The end of the last selected beat; None plays to the end of the song.
    pub to: Option<BeatRef>,
}

impl EditorSession {
    /// The selected beats, or from the cursor on.
    pub fn play_start(&self) -> PlayStart {
        let Some(selection) = self.selection() else {
            return PlayStart {
                from: self.cursor().into(),
                to: None,
            };
        };
        let (from, last) = selection.range();
        PlayStart {
            from,
            to: Some(BeatRef {
                bar: last.bar,
                pos: last.pos + self.length_at(last),
            }),
        }
    }

    /// The notes of the beat at `place` in the cursor's track and voice.
    pub fn notes_at(&self, place: Cursor) -> Vec<Note> {
        let voice = self
            .document()
            .song()
            .tracks
            .get(place.track)
            .and_then(|track| track.bars.get(place.bar)?.voices.get(place.voice));
        voice
            .and_then(|voice| voice.beats.get(voice.beat_at(place.pos)?))
            .map_or_else(Vec::new, |beat| beat.content.notes().collect())
    }

    /// The note that the beat at `place` has and did not have in `before`: a new fret, or a
    /// fret moved to another string.
    pub fn typed_note(&self, place: Cursor, before: &[Note]) -> Option<Note> {
        self.notes_at(place).into_iter().find(|note| {
            !before
                .iter()
                .any(|old| (old.string, old.fret) == (note.string, note.fret))
        })
    }

    /// The length of the beat at `place`, nothing at the append point.
    fn length_at(&self, place: BeatRef) -> Fraction {
        let cursor = self.cursor();
        let voice = self
            .document()
            .song()
            .tracks
            .get(cursor.track)
            .and_then(|track| track.bars.get(place.bar)?.voices.get(cursor.voice));
        voice
            .and_then(|voice| voice.beats.get(voice.beat_at(place.pos)?))
            .map_or(Fraction::ZERO, |beat| beat.duration.length())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EditorKey, Fret, OpenDocument, sample_song};

    fn sample() -> OpenDocument {
        OpenDocument::new(sample_song())
    }

    #[test]
    fn play_starts_at_the_cursor_and_a_selection_ends_with_its_last_beat() {
        let mut open = sample();
        let session = open.session_mut();
        session.press(EditorKey::Right).expect("moves");
        let eighth = Fraction::new(1, 8);
        let second = BeatRef {
            bar: 0,
            pos: eighth,
        };
        assert_eq!(
            session.play_start(),
            PlayStart {
                from: second,
                to: None
            }
        );

        session.press(EditorKey::ExtendRight).expect("selects");
        assert_eq!(
            session.play_start(),
            PlayStart {
                from: second,
                to: Some(BeatRef {
                    bar: 0,
                    pos: Fraction::new(3, 8),
                }),
            }
        );
    }

    #[test]
    fn a_typed_fret_is_the_note_to_hear() {
        let mut open = sample();
        let session = open.session_mut();
        let place = session.cursor();
        let before = session.notes_at(place);
        session.press(EditorKey::Digit(5)).expect("writes");
        let note = session.typed_note(place, &before).expect("a new note");
        assert_eq!((note.string, note.fret), (place.string, Fret::Number(5)));

        let before = session.notes_at(place);
        assert_eq!(session.typed_note(place, &before), None);
    }
}
