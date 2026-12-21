//! The keyboard cursor, editor keys and the editing session that maps keys to commands.

use crate::{
    Address, Author, Bar, Beat, BeatPosition, Command, CommandError, DeleteBeat, DeleteNote,
    Document, Fraction, HistoryError, MAX_FRET, Note, NoteInput, NotePosition, NoteValue, Outcome,
    Revision, STRING_COUNT, SetDuration, SetNote, SetTie, Song, StepError, WriteBeat,
    fill_durations,
};

/// A key as the editor understands it. The UI maps platform key events to these.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum EditorKey {
    /// A fret digit 0..=9.
    Digit(u8),
    Left,
    Right,
    Up,
    Down,
    /// Ctrl+1..Ctrl+8: whole (1) to 128th (8).
    NoteLength(u8),
    /// `[` and `]`.
    Halve,
    Double,
    /// `.`: cycle 0, 1, 2 dots.
    Dot,
    /// `T`.
    Tie,
    /// `R`.
    Rest,
    /// Delete or Backspace.
    Delete,
    /// Space: pad the bar with rests.
    Pad,
    Undo,
    Redo,
}

/// The keyboard cursor: zero-based track, bar and voice, a beat start or the bar's append
/// point (`pos` = voice length, only while the voice is short), and a string 1..=6.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Cursor {
    pub track: usize,
    pub bar: usize,
    pub voice: usize,
    pub pos: Fraction,
    pub string: u8,
}

impl Cursor {
    pub const START: Self = Self {
        track: 0,
        bar: 0,
        voice: 0,
        pos: Fraction::ZERO,
        string: 1,
    };

    /// The 1-based command position of the cursor's beat.
    pub fn beat_position(self) -> BeatPosition {
        BeatPosition {
            track: u32::try_from(self.track).expect("track index fits u32") + 1,
            bar: u32::try_from(self.bar).expect("bar index fits u32") + 1,
            voice: u32::try_from(self.voice).expect("voice index fits u32") + 1,
            pos: self.pos,
        }
    }

    pub fn note_position(self) -> NotePosition {
        NotePosition {
            beat: self.beat_position(),
            string: self.string,
        }
    }
}

#[derive(Clone, Debug)]
struct DigitRun {
    cursor: Cursor,
    digit: u8,
    revision: Revision,
    folds: bool,
    command: Command,
}

fn command_with_fret(command: &Command, fret: u8) -> Command {
    match command {
        Command::WriteBeat(command) => {
            let mut command = command.clone();
            command
                .notes
                .first_mut()
                .expect("digit write has a note")
                .fret = fret;
            Command::WriteBeat(command)
        }
        Command::SetNote(command) => Command::SetNote(SetNote {
            at: command.at,
            fret,
        }),
        other => other.clone(),
    }
}

fn positions_for(song: &Song, cursor: Cursor) -> Vec<Fraction> {
    let Some(bar) = song
        .tracks
        .get(cursor.track)
        .and_then(|track| track.bars.get(cursor.bar))
    else {
        return vec![Fraction::ZERO];
    };
    let Some(voice) = bar.voices.get(cursor.voice) else {
        return vec![Fraction::ZERO];
    };
    if voice.beats.is_empty() {
        return vec![Fraction::ZERO];
    }
    let mut positions = voice.starts();
    if voice.length() < bar.meter.length() {
        positions.push(voice.length());
    }
    positions
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum KeyEffect {
    /// The song changed (or a key was folded into the last step).
    Edited(Outcome),
    /// Only the cursor or the current note value changed.
    Cursor,
    /// The key does nothing here.
    Nothing,
}

#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum EditError {
    #[error(transparent)]
    Command(#[from] CommandError),
    #[error(transparent)]
    Step(#[from] StepError),
    #[error(transparent)]
    History(#[from] HistoryError),
}

pub struct EditorSession {
    document: Document,
    cursor: Cursor,
    value: NoteValue,
    digit: Option<DigitRun>,
}

impl EditorSession {
    /// Cursor at `Cursor::START` (normalized), note value a plain quarter, no digit run.
    pub fn new(document: Document) -> Self {
        let mut session = Self {
            document,
            cursor: Cursor::START,
            value: NoteValue::plain(4),
            digit: None,
        };
        session.normalize_cursor();
        session
    }

    /// Run `f` on the document (agent calls), end any digit run, keep the cursor valid.
    pub fn edit_document<T>(&mut self, f: impl FnOnce(&mut Document) -> T) -> T {
        self.digit = None;
        let result = f(&mut self.document);
        self.normalize_cursor();
        result
    }

    pub fn document(&self) -> &Document {
        &self.document
    }

    pub fn cursor(&self) -> Cursor {
        self.cursor
    }

    /// Place the cursor (scenes, later the mouse); normalized; ends a digit run.
    pub fn set_cursor(&mut self, cursor: Cursor) {
        self.cursor = cursor;
        self.digit = None;
        self.normalize_cursor();
    }

    /// The note value new beats get.
    pub fn note_value(&self) -> NoteValue {
        self.value
    }

    /// The cursor as a drawing address: the beat index, or the beat count at the append point.
    pub fn cursor_address(&self) -> Address {
        let beat = self.beat_index().unwrap_or_else(|| {
            self.bar()
                .and_then(|bar| bar.voices.get(self.cursor.voice))
                .map_or(0, |voice| voice.beats.len())
        });
        Address {
            track: self.cursor.track,
            bar: self.cursor.bar,
            voice: self.cursor.voice,
            beat,
            string: Some(self.cursor.string),
        }
    }

    pub fn press(&mut self, key: EditorKey) -> Result<KeyEffect, EditError> {
        if !matches!(key, EditorKey::Digit(_)) {
            self.digit = None;
        }
        match key {
            EditorKey::Up => {
                if self.cursor.string <= 1 {
                    Ok(KeyEffect::Nothing)
                } else {
                    self.cursor.string -= 1;
                    Ok(KeyEffect::Cursor)
                }
            }
            EditorKey::Down => {
                if self.cursor.string >= STRING_COUNT {
                    Ok(KeyEffect::Nothing)
                } else {
                    self.cursor.string += 1;
                    Ok(KeyEffect::Cursor)
                }
            }
            EditorKey::Left => self.move_left(),
            EditorKey::Right => self.move_right(),
            EditorKey::Digit(digit) => self.press_digit(digit),
            EditorKey::NoteLength(k) => self.press_note_length(k),
            EditorKey::Halve => self.press_halve_double(false),
            EditorKey::Double => self.press_halve_double(true),
            EditorKey::Dot => self.press_dot(),
            EditorKey::Tie => self.press_tie(),
            EditorKey::Rest => self.press_rest(),
            EditorKey::Delete => self.press_delete(),
            EditorKey::Pad => self.press_pad(),
            EditorKey::Undo => {
                let outcome = self.document.undo()?;
                self.normalize_cursor();
                Ok(KeyEffect::Edited(outcome))
            }
            EditorKey::Redo => {
                let outcome = self.document.redo()?;
                self.normalize_cursor();
                Ok(KeyEffect::Edited(outcome))
            }
        }
    }

    fn normalize_cursor(&mut self) {
        let mut cursor = self.cursor;
        let positions = {
            let song = self.document.song();
            let track_count = song.tracks.len();
            cursor.track = cursor.track.min(track_count.saturating_sub(1));
            let bar_count = song
                .tracks
                .get(cursor.track)
                .map_or(0, |track| track.bars.len());
            cursor.bar = cursor.bar.min(bar_count.saturating_sub(1));
            cursor.string = cursor.string.clamp(1, STRING_COUNT);
            positions_for(song, cursor)
        };
        if !positions.contains(&cursor.pos) {
            cursor.pos = positions
                .iter()
                .filter(|&&position| position < cursor.pos)
                .max()
                .copied()
                .unwrap_or_else(|| positions.first().copied().unwrap_or(Fraction::ZERO));
        }
        self.cursor = cursor;
    }

    fn bar(&self) -> Option<&Bar> {
        self.document
            .song()
            .tracks
            .get(self.cursor.track)?
            .bars
            .get(self.cursor.bar)
    }

    fn beat_index(&self) -> Option<usize> {
        let bar = self.bar()?;
        bar.voices.get(self.cursor.voice)?.beat_at(self.cursor.pos)
    }

    fn current_beat(&self) -> Option<&Beat> {
        let index = self.beat_index()?;
        let bar = self.bar()?;
        bar.voices.get(self.cursor.voice)?.beats.get(index)
    }

    fn cursor_note(&self) -> Option<Note> {
        let index = self.beat_index()?;
        let bar = self.bar()?;
        bar.voices
            .get(self.cursor.voice)?
            .beats
            .get(index)?
            .content
            .notes()
            .find(|note| note.string == self.cursor.string)
    }

    fn source_value(&self) -> NoteValue {
        let Some(beat) = self.current_beat() else {
            return self.value;
        };
        match NoteValue::of_duration(beat.duration) {
            Some(mut value) => {
                value.tuplet = None;
                value
            }
            None => self.value,
        }
    }

    fn apply_edit(&mut self, label: &str, command: &Command) -> Result<KeyEffect, EditError> {
        let outcome = self.document.apply(Author::User, label, command)?;
        self.normalize_cursor();
        Ok(KeyEffect::Edited(outcome))
    }

    fn set_value_and_duration(
        &mut self,
        value: NoteValue,
        label: &str,
    ) -> Result<KeyEffect, EditError> {
        if self.beat_index().is_some() {
            let command = Command::SetDuration(SetDuration {
                at: self.cursor.beat_position(),
                value,
            });
            let outcome = self.document.apply(Author::User, label, &command)?;
            self.value = value;
            self.normalize_cursor();
            Ok(KeyEffect::Edited(outcome))
        } else {
            self.value = value;
            Ok(KeyEffect::Cursor)
        }
    }

    fn move_left(&mut self) -> Result<KeyEffect, EditError> {
        let positions = positions_for(self.document.song(), self.cursor);
        let index = positions
            .iter()
            .position(|&position| position == self.cursor.pos)
            .expect("cursor is normalized");
        if index > 0 {
            self.cursor.pos = positions[index - 1];
            Ok(KeyEffect::Cursor)
        } else if self.cursor.bar == 0 {
            Ok(KeyEffect::Nothing)
        } else {
            self.cursor.bar -= 1;
            let previous = positions_for(self.document.song(), self.cursor);
            self.cursor.pos = previous.last().copied().unwrap_or(Fraction::ZERO);
            Ok(KeyEffect::Cursor)
        }
    }

    fn move_right(&mut self) -> Result<KeyEffect, EditError> {
        let positions = positions_for(self.document.song(), self.cursor);
        let index = positions
            .iter()
            .position(|&position| position == self.cursor.pos)
            .expect("cursor is normalized");
        if let Some(&next) = positions.get(index + 1) {
            self.cursor.pos = next;
            return Ok(KeyEffect::Cursor);
        }
        let bar_count = self
            .document
            .song()
            .tracks
            .get(self.cursor.track)
            .map_or(0, |track| track.bars.len());
        if self.cursor.bar + 1 < bar_count {
            self.cursor.bar += 1;
            self.cursor.pos = Fraction::ZERO;
            self.normalize_cursor();
            Ok(KeyEffect::Cursor)
        } else {
            Ok(KeyEffect::Nothing)
        }
    }

    fn press_digit(&mut self, digit: u8) -> Result<KeyEffect, EditError> {
        if digit > 9 {
            return Ok(KeyEffect::Nothing);
        }
        if let Some(run) = self.digit.as_ref()
            && run.cursor == self.cursor
            && (run.digit == 1 || run.digit == 2)
        {
            let fret = 10 * run.digit + digit;
            if fret <= MAX_FRET {
                let label = format!("Write fret {fret}");
                let command = command_with_fret(&run.command, fret);
                let folds = run.folds;
                let revision = run.revision;
                self.digit = None;
                let outcome = if folds && self.document.revision() == revision {
                    self.document.amend_last(Author::User, &label, &command)?
                } else {
                    self.document.apply(Author::User, &label, &command)?
                };
                self.normalize_cursor();
                return Ok(KeyEffect::Edited(outcome));
            }
        }
        let label = format!("Write fret {digit}");
        let command = if self.beat_index().is_some() {
            Command::SetNote(SetNote {
                at: self.cursor.note_position(),
                fret: digit,
            })
        } else {
            Command::WriteBeat(WriteBeat {
                at: self.cursor.beat_position(),
                value: self.value,
                notes: vec![NoteInput {
                    string: self.cursor.string,
                    fret: digit,
                }],
            })
        };
        let outcome = self.document.apply(Author::User, &label, &command)?;
        self.normalize_cursor();
        self.digit = Some(DigitRun {
            cursor: self.cursor,
            digit,
            revision: outcome.revision,
            folds: outcome.changed,
            command,
        });
        Ok(KeyEffect::Edited(outcome))
    }

    fn press_note_length(&mut self, k: u8) -> Result<KeyEffect, EditError> {
        if !(1..=8).contains(&k) {
            return Ok(KeyEffect::Nothing);
        }
        let value = NoteValue::plain(1_i64 << (k - 1));
        self.set_value_and_duration(value, "Set note length")
    }

    fn press_halve_double(&mut self, double: bool) -> Result<KeyEffect, EditError> {
        let from = self.source_value();
        let length = if double {
            from.length * Fraction::new(2, 1)
        } else {
            from.length / Fraction::new(2, 1)
        };
        if length < Fraction::new(1, 128) || length > Fraction::new(1, 1) {
            return Ok(KeyEffect::Nothing);
        }
        let label = if double { "Double note" } else { "Halve note" };
        self.set_value_and_duration(NoteValue { length, ..from }, label)
    }

    fn press_dot(&mut self) -> Result<KeyEffect, EditError> {
        let from = self.source_value();
        let dots = match from.dots {
            0 => 1,
            1 => 2,
            _ => 0,
        };
        self.set_value_and_duration(NoteValue { dots, ..from }, "Dot note")
    }

    fn press_tie(&mut self) -> Result<KeyEffect, EditError> {
        let Some(note) = self.cursor_note() else {
            return Ok(KeyEffect::Nothing);
        };
        let tied = !note.tied;
        let label = if tied { "Tie" } else { "Untie" };
        let command = Command::SetTie(SetTie {
            at: self.cursor.note_position(),
            tied,
        });
        self.apply_edit(label, &command)
    }

    fn press_rest(&mut self) -> Result<KeyEffect, EditError> {
        let command = if self.beat_index().is_some() {
            Command::DeleteBeat(DeleteBeat {
                at: self.cursor.beat_position(),
            })
        } else {
            Command::WriteBeat(WriteBeat {
                at: self.cursor.beat_position(),
                value: self.value,
                notes: Vec::new(),
            })
        };
        self.apply_edit("Rest", &command)
    }

    fn press_delete(&mut self) -> Result<KeyEffect, EditError> {
        if self.cursor_note().is_none() {
            return Ok(KeyEffect::Nothing);
        }
        let command = Command::DeleteNote(DeleteNote {
            at: self.cursor.note_position(),
        });
        self.apply_edit("Delete note", &command)
    }

    fn press_pad(&mut self) -> Result<KeyEffect, EditError> {
        let (meter, length) = {
            let Some(bar) = self.bar() else {
                return Ok(KeyEffect::Nothing);
            };
            let length = bar
                .voices
                .get(self.cursor.voice)
                .map_or(Fraction::ZERO, |voice| voice.length());
            (bar.meter.length(), length)
        };
        if length >= meter {
            return Ok(KeyEffect::Nothing);
        }
        let mut commands = Vec::new();
        let mut pos = length;
        for duration in fill_durations(length, meter - length) {
            let Some(value) = NoteValue::of_duration(duration) else {
                return Ok(KeyEffect::Nothing);
            };
            let at = BeatPosition {
                pos,
                ..self.cursor.beat_position()
            };
            commands.push(Command::WriteBeat(WriteBeat {
                at,
                value,
                notes: Vec::new(),
            }));
            pos = pos + duration.length();
        }
        if commands.is_empty() {
            return Ok(KeyEffect::Nothing);
        }
        let outcome = self
            .document
            .apply_all(Author::User, "Pad bar", &commands)?;
        self.normalize_cursor();
        Ok(KeyEffect::Edited(outcome))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        BarFill, BarRef, Beat, BeatContent, Duration, Fret, HistoryError, Note, Touched,
        new_document_song, sample_song,
    };

    fn sample_session() -> EditorSession {
        EditorSession::new(Document::new(sample_song()))
    }

    fn press(session: &mut EditorSession, key: EditorKey) -> KeyEffect {
        session.press(key).expect("key succeeds")
    }

    fn first_fret(session: &EditorSession) -> Fret {
        session.document().song().tracks[0].bars[0].voices[0].beats[0]
            .content
            .notes()
            .next()
            .expect("a note")
            .fret
    }

    #[test]
    fn typing_bar_one_into_a_new_document_matches_the_sample() {
        let mut session = EditorSession::new(Document::new(new_document_song()));
        press(&mut session, EditorKey::NoteLength(4));
        for _ in 0..4 {
            press(&mut session, EditorKey::Down);
        }
        press(&mut session, EditorKey::Digit(9));
        press(&mut session, EditorKey::Right);
        press(&mut session, EditorKey::Up);
        press(&mut session, EditorKey::Digit(7));
        press(&mut session, EditorKey::Right);
        press(&mut session, EditorKey::Digit(1));
        press(&mut session, EditorKey::Digit(0));
        press(&mut session, EditorKey::Right);
        press(&mut session, EditorKey::Up);
        press(&mut session, EditorKey::Digit(1));
        press(&mut session, EditorKey::Digit(0));
        press(&mut session, EditorKey::Right);
        press(&mut session, EditorKey::Down);
        press(&mut session, EditorKey::Down);
        press(&mut session, EditorKey::Digit(1));
        press(&mut session, EditorKey::Digit(0));
        press(&mut session, EditorKey::Right);
        press(&mut session, EditorKey::Up);
        press(&mut session, EditorKey::Digit(9));
        press(&mut session, EditorKey::Right);
        press(&mut session, EditorKey::Up);
        press(&mut session, EditorKey::Digit(8));
        press(&mut session, EditorKey::Right);
        press(&mut session, EditorKey::Up);
        press(&mut session, EditorKey::Digit(7));
        assert_eq!(
            session.document().song().tracks[0].bars[0],
            sample_song().tracks[0].bars[0]
        );
        assert_eq!(session.document().history().len(), 8);
        assert_eq!(
            session.cursor(),
            Cursor {
                track: 0,
                bar: 0,
                voice: 0,
                pos: Fraction::new(7, 8),
                string: 2,
            }
        );
    }

    #[test]
    fn two_digit_fret_updates_every_barline_piece() {
        let mut session = sample_session();
        session.set_cursor(Cursor {
            track: 0,
            bar: 3,
            voice: 0,
            pos: Fraction::new(7, 8),
            string: 1,
        });
        press(&mut session, EditorKey::Digit(1));
        press(&mut session, EditorKey::Digit(2));

        let song = session.document().song();
        let bar4 = &song.tracks[0].bars[3];
        let beat4_index = bar4.voices[0]
            .beat_at(Fraction::new(7, 8))
            .expect("beat at bar 4 pos 7/8");
        let beat4 = &bar4.voices[0].beats[beat4_index];
        assert_eq!(beat4.duration, Duration::plain(8));
        assert_eq!(
            beat4.content.notes().find(|note| note.string == 1),
            Some(Note::new(1, Fret::Number(12)))
        );

        let beat5 = &song.tracks[0].bars[4].voices[0].beats[0];
        assert_eq!(beat5.duration, Duration::plain(8));
        assert_eq!(
            beat5.content.notes().find(|note| note.string == 1),
            Some(Note {
                string: 1,
                fret: Fret::Number(12),
                tied: true,
            })
        );
        assert_eq!(session.document().history().len(), 1);
        assert_eq!(session.document().history()[0].label, "Write fret 12");
    }

    #[test]
    fn digits_on_an_empty_append_point_follow_two_digit_rules() {
        let mut session = EditorSession::new(Document::new(new_document_song()));
        press(&mut session, EditorKey::Digit(2));
        press(&mut session, EditorKey::Digit(5));
        assert_eq!(first_fret(&session), Fret::Number(5));
        assert_eq!(session.document().history().len(), 2);
        assert_eq!(
            session.document().song().tracks[0].bars[0].voices[0]
                .beats
                .len(),
            1
        );

        let mut session = EditorSession::new(Document::new(new_document_song()));
        press(&mut session, EditorKey::Digit(1));
        press(&mut session, EditorKey::Digit(1));
        assert_eq!(first_fret(&session), Fret::Number(11));
        assert_eq!(session.document().history().len(), 1);
        assert_eq!(session.document().history()[0].label, "Write fret 11");

        let mut session = EditorSession::new(Document::new(new_document_song()));
        press(&mut session, EditorKey::Digit(2));
        press(&mut session, EditorKey::Digit(4));
        assert_eq!(first_fret(&session), Fret::Number(24));
        assert_eq!(session.document().history().len(), 1);

        let mut session = EditorSession::new(Document::new(new_document_song()));
        press(&mut session, EditorKey::Digit(0));
        press(&mut session, EditorKey::Digit(1));
        assert_eq!(first_fret(&session), Fret::Number(1));

        let mut session = EditorSession::new(Document::new(new_document_song()));
        press(&mut session, EditorKey::Digit(1));
        press(&mut session, EditorKey::Digit(0));
        assert_eq!(first_fret(&session), Fret::Number(10));
        assert_eq!(session.document().history().len(), 1);
        press(&mut session, EditorKey::Undo);
        assert!(
            session.document().song().tracks[0].bars[0].voices[0]
                .beats
                .is_empty()
        );
    }

    #[test]
    fn cursor_moves_across_positions_bars_and_edges() {
        let mut session = sample_session();
        let start = session.cursor();
        assert_eq!(session.press(EditorKey::Left).unwrap(), KeyEffect::Nothing);
        assert_eq!(session.cursor(), start);

        session.set_cursor(Cursor {
            track: 0,
            bar: 0,
            voice: 0,
            pos: Fraction::new(7, 8),
            string: 1,
        });
        assert_eq!(session.press(EditorKey::Right).unwrap(), KeyEffect::Cursor);
        assert_eq!(session.cursor().bar, 1);
        assert_eq!(session.cursor().pos, Fraction::ZERO);

        session.set_cursor(Cursor {
            track: 0,
            bar: 3,
            voice: 0,
            pos: Fraction::new(3, 4),
            string: 1,
        });
        assert_eq!(session.press(EditorKey::Right).unwrap(), KeyEffect::Cursor);
        assert_eq!(session.cursor().bar, 3);
        assert_eq!(session.cursor().pos, Fraction::new(7, 8));
        assert_eq!(session.press(EditorKey::Right).unwrap(), KeyEffect::Cursor);
        assert_eq!(session.cursor().bar, 4);
        assert_eq!(session.cursor().pos, Fraction::ZERO);
    }

    #[test]
    fn pad_fills_a_short_bar_then_does_nothing_when_full() {
        let mut session = sample_session();
        session.set_cursor(Cursor {
            track: 0,
            bar: 3,
            voice: 0,
            pos: Fraction::new(3, 4),
            string: 1,
        });
        let outcome = match press(&mut session, EditorKey::Pad) {
            KeyEffect::Edited(outcome) => outcome,
            other => panic!("expected an edit, got {other:?}"),
        };
        assert!(outcome.changed);
        assert_eq!(
            outcome.touched,
            Touched::Bars(vec![BarRef { track: 0, bar: 3 }])
        );
        let bar = &session.document().song().tracks[0].bars[3];
        assert_eq!(bar.fill(0), BarFill::Full);
        assert_eq!(bar.voices[0].beats.len(), 5);
        assert_eq!(
            bar.voices[0].beats.last().unwrap(),
            &Beat {
                duration: Duration::plain(8),
                content: BeatContent::Rest,
            }
        );
        let revision = session.document().revision();
        let history = session.document().history().len();
        assert_eq!(session.press(EditorKey::Pad).unwrap(), KeyEffect::Nothing);
        assert_eq!(session.document().revision(), revision);
        assert_eq!(session.document().history().len(), history);
    }

    #[test]
    fn rest_dot_and_undo_on_a_fresh_session() {
        let mut session = sample_session();
        let outcome = match press(&mut session, EditorKey::Rest) {
            KeyEffect::Edited(outcome) => outcome,
            other => panic!("expected an edit, got {other:?}"),
        };
        assert!(outcome.changed);
        let beats = &session.document().song().tracks[0].bars[0].voices[0].beats;
        assert_eq!(beats.len(), 8);
        assert_eq!(
            beats[0],
            Beat {
                duration: Duration::plain(8),
                content: BeatContent::Rest,
            }
        );

        let mut session = sample_session();
        session.set_cursor(Cursor {
            track: 0,
            bar: 5,
            voice: 0,
            pos: Fraction::ZERO,
            string: 1,
        });
        let outcome = match press(&mut session, EditorKey::Dot) {
            KeyEffect::Edited(outcome) => outcome,
            other => panic!("expected an edit, got {other:?}"),
        };
        assert!(outcome.changed);
        let bar = &session.document().song().tracks[0].bars[5];
        assert_eq!(
            bar.voices[0].beats,
            vec![
                Beat {
                    duration: Duration {
                        base: Fraction::new(1, 4),
                        dots: 1,
                    },
                    content: BeatContent::Notes {
                        first: Note::new(3, Fret::Number(9)),
                        others: vec![],
                    },
                },
                Beat {
                    duration: Duration::plain(8),
                    content: BeatContent::Rest,
                },
                Beat {
                    duration: Duration::plain(4),
                    content: BeatContent::Rest,
                },
                Beat {
                    duration: Duration::plain(4),
                    content: BeatContent::Notes {
                        first: Note::new(2, Fret::Number(8)),
                        others: vec![],
                    },
                },
            ]
        );
        assert_eq!(bar.voices[0].length(), Fraction::new(1, 1));

        let mut session = sample_session();
        assert_eq!(
            session.press(EditorKey::Undo).unwrap_err(),
            EditError::History(HistoryError::NothingToUndo)
        );
    }
}
