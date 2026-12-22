//! The selected range of beats: its ends, growing it, and keeping it on existing beats.

use super::{Cursor, EditorSession, KeyEffect};
use crate::{Address, Bar, Fraction, Song, Voice};

/// Where a beat starts in the cursor's track and voice. Orders in reading order.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct BeatRef {
    pub bar: usize,
    pub pos: Fraction,
}

impl From<Cursor> for BeatRef {
    fn from(cursor: Cursor) -> Self {
        Self {
            bar: cursor.bar,
            pos: cursor.pos,
        }
    }
}

/// A contiguous reading-order range of beats, all strings. `focus` is the cursor's end.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Selection {
    pub anchor: BeatRef,
    pub focus: BeatRef,
}

impl Selection {
    /// First and last beat in reading order.
    pub fn range(self) -> (BeatRef, BeatRef) {
        (self.anchor.min(self.focus), self.anchor.max(self.focus))
    }
}

impl EditorSession {
    pub fn selection(&self) -> Option<Selection> {
        self.selection
    }

    /// The cursor on beat `beat` of `bar` (the beat count is the append point), keeping the
    /// current string when `string` is None.
    pub fn cursor_at(&self, bar: usize, beat: usize, string: Option<u8>) -> Cursor {
        self.cursor_in(self.cursor.voice, bar, beat, string)
    }

    /// `cursor_at` in voice `voice`, as for a click on a note of that voice.
    pub fn cursor_in(&self, voice: usize, bar: usize, beat: usize, string: Option<u8>) -> Cursor {
        let cursor = Cursor {
            voice,
            bar,
            string: string.unwrap_or(self.cursor.string),
            ..self.cursor
        };
        let pos = voice_of(self.document.song(), cursor, bar).map_or(Fraction::ZERO, |voice| {
            voice
                .starts()
                .get(beat)
                .copied()
                .unwrap_or_else(|| voice.length())
        });
        Cursor { pos, ..cursor }
    }

    /// Select the beats from `anchor` to `focus` and put the cursor on the focus end. An end
    /// that is on no beat takes the nearest one; a range without beats only moves the cursor.
    pub fn select_range(&mut self, anchor: Cursor, focus: Cursor) {
        self.set_cursor(focus);
        self.select_beats(anchor.into(), focus.into());
    }

    /// Select from where the selection started, or else from the cursor, to `focus`.
    pub fn extend_to(&mut self, focus: Cursor) {
        let anchor = self.selection.map_or(self.cursor, |selection| Cursor {
            bar: selection.anchor.bar,
            pos: selection.anchor.pos,
            ..self.cursor
        });
        self.select_range(anchor, focus);
    }

    /// The selected beats in reading order.
    pub fn selected_beats(&self) -> impl Iterator<Item = Address> + '_ {
        let cursor = self.cursor;
        self.selection.into_iter().flat_map(move |selection| {
            let (first, last) = selection.range();
            (first.bar..=last.bar).flat_map(move |bar| {
                voice_of(self.document.song(), cursor, bar)
                    .map_or_else(Vec::new, Voice::starts)
                    .into_iter()
                    .enumerate()
                    .filter(move |&(_, pos)| (first..=last).contains(&BeatRef { bar, pos }))
                    .map(move |(beat, _)| Address {
                        track: cursor.track,
                        bar,
                        voice: cursor.voice,
                        beat,
                        string: None,
                    })
            })
        })
    }

    /// True when the cursor's track and voice have a beat.
    pub fn has_beats(&self) -> bool {
        let song = self.document.song();
        let bars = song
            .tracks
            .get(self.cursor.track)
            .map_or(0, |track| track.bars.len());
        (0..bars).any(|bar| {
            voice_of(song, self.cursor, bar).is_some_and(|voice| !voice.beats.is_empty())
        })
    }

    pub(super) fn extend_selection(&mut self, forward: bool) -> KeyEffect {
        let beats = self.all_beats();
        let cursor = BeatRef::from(self.cursor);
        let step = |index: usize| {
            if forward {
                (index + 1).min(beats.len() - 1)
            } else {
                index.saturating_sub(1)
            }
        };
        let (anchor, focus) = match (self.selection, beats.binary_search(&cursor)) {
            (Some(selection), Ok(index)) => (selection.anchor, beats[step(index)]),
            (None, Ok(index)) => (cursor, beats[step(index)]),
            // Off a beat (the append point): take the neighbour on that side.
            (_, Err(after)) => {
                let index = if forward {
                    Some(after)
                } else {
                    after.checked_sub(1)
                };
                let Some(&beat) = index.and_then(|index| beats.get(index)) else {
                    return KeyEffect::Nothing;
                };
                (beat, beat)
            }
        };
        self.apply_selection(anchor, focus)
    }

    pub(super) fn select_all(&mut self) -> KeyEffect {
        let beats = self.all_beats();
        match (beats.first(), beats.last()) {
            (Some(&first), Some(&last)) => self.apply_selection(first, last),
            _ => KeyEffect::Nothing,
        }
    }

    pub(super) fn clear_selection(&mut self) -> KeyEffect {
        match self.selection.take() {
            Some(_) => KeyEffect::Cursor,
            None => KeyEffect::Nothing,
        }
    }

    /// After an edit: move both ends to beats that exist, or drop the selection.
    pub(super) fn normalize_selection(&mut self) {
        let Some(selection) = self.selection else {
            return;
        };
        let snap = |end: BeatRef| {
            let starts = voice_of(self.document.song(), self.cursor, end.bar)?.starts();
            let pos = starts
                .into_iter()
                .take_while(|&pos| pos <= end.pos)
                .last()?;
            Some(BeatRef { bar: end.bar, pos })
        };
        self.selection = snap(selection.anchor)
            .filter(|_| !self.selected_bars_shifted())
            .zip(snap(selection.focus))
            .map(|(anchor, focus)| Selection { anchor, focus });
        if let Some(Selection { focus, .. }) = self.selection {
            self.remember_selected_bars();
            self.cursor.bar = focus.bar;
            self.cursor.pos = focus.pos;
        }
    }

    /// True when bars were inserted or deleted at or before the selection, so that its bar
    /// numbers now name other bars.
    fn selected_bars_shifted(&self) -> bool {
        let bars = self.cursor_track_bars();
        bars.len() != self.selection_bars.0 && !bars.starts_with(&self.selection_bars.1)
    }

    /// Keep the bar count and the bars up to the end of the selection.
    fn remember_selected_bars(&mut self) {
        let Some(selection) = self.selection else {
            return;
        };
        let bars = self.cursor_track_bars();
        let end = (selection.range().1.bar + 1).min(bars.len());
        self.selection_bars = (bars.len(), bars[..end].to_vec());
    }

    fn cursor_track_bars(&self) -> &[Bar] {
        self.document
            .song()
            .tracks
            .get(self.cursor.track)
            .map_or(&[], |track| &track.bars)
    }

    fn select_beats(&mut self, anchor: BeatRef, focus: BeatRef) {
        let beats = self.all_beats();
        // The beat an end stands on, else the nearest one inside the range.
        let resolve = |end: BeatRef, is_first: bool| {
            beats
                .iter()
                .rfind(|beat| beat.bar == end.bar && beat.pos <= end.pos)
                .or_else(|| {
                    if is_first {
                        beats.iter().find(|&&beat| beat > end)
                    } else {
                        beats.iter().rfind(|&&beat| beat < end)
                    }
                })
                .copied()
        };
        let forward = anchor <= focus;
        let (Some(from), Some(to)) = (resolve(anchor, forward), resolve(focus, !forward)) else {
            return;
        };
        if from == to || (from < to) == forward {
            self.apply_selection(from, to);
        }
    }

    fn apply_selection(&mut self, anchor: BeatRef, focus: BeatRef) -> KeyEffect {
        let selection = Some(Selection { anchor, focus });
        if self.selection == selection {
            return KeyEffect::Nothing;
        }
        self.selection = selection;
        self.remember_selected_bars();
        self.cursor.bar = focus.bar;
        self.cursor.pos = focus.pos;
        KeyEffect::Cursor
    }

    /// Every beat of the cursor's track and voice, in reading order.
    fn all_beats(&self) -> Vec<BeatRef> {
        let song = self.document.song();
        let bar_count = song
            .tracks
            .get(self.cursor.track)
            .map_or(0, |track| track.bars.len());
        (0..bar_count)
            .flat_map(|bar| {
                voice_of(song, self.cursor, bar)
                    .map_or_else(Vec::new, Voice::starts)
                    .into_iter()
                    .map(move |pos| BeatRef { bar, pos })
            })
            .collect()
    }
}

/// The voice of bar `bar` on the cursor's track and voice.
fn voice_of(song: &Song, cursor: Cursor, bar: usize) -> Option<&Voice> {
    song.tracks
        .get(cursor.track)?
        .bars
        .get(bar)?
        .voices
        .get(cursor.voice)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Author, Command, DeleteBars, Document, EditorKey, Fret, NoteValue, new_document_song,
        sample_song,
    };

    fn session() -> EditorSession {
        EditorSession::new(Document::new(sample_song()))
    }

    fn press(session: &mut EditorSession, key: EditorKey) -> KeyEffect {
        session.press(key).expect("key succeeds")
    }

    fn selected(session: &EditorSession) -> Vec<(usize, usize)> {
        session
            .selected_beats()
            .map(|address| (address.bar, address.beat))
            .collect()
    }

    /// Select from (bar, beat) to (bar, beat), as a drag does.
    fn drag(session: &mut EditorSession, from: (usize, usize), to: (usize, usize)) {
        let anchor = session.cursor_at(from.0, from.1, None);
        let focus = session.cursor_at(to.0, to.1, None);
        session.select_range(anchor, focus);
    }

    fn durations(session: &EditorSession, bar: usize) -> Vec<Fraction> {
        session.document().song().tracks[0].bars[bar].voices[0]
            .beats
            .iter()
            .map(|beat| beat.duration.length())
            .collect()
    }

    fn eighth() -> Fraction {
        Fraction::new(1, 8)
    }

    fn sixteenth() -> Fraction {
        Fraction::new(1, 16)
    }

    #[test]
    fn shift_arrows_grow_and_shrink_across_barlines() {
        let mut session = session();
        press(&mut session, EditorKey::ExtendRight);
        assert_eq!(selected(&session), vec![(0, 0), (0, 1)]);
        assert_eq!(session.cursor().pos, eighth());

        drag(&mut session, (0, 6), (0, 7));
        press(&mut session, EditorKey::ExtendRight);
        assert_eq!(selected(&session), vec![(0, 6), (0, 7), (1, 0)]);
        assert_eq!(
            (session.cursor().bar, session.cursor().pos),
            (1, Fraction::ZERO)
        );
        press(&mut session, EditorKey::ExtendLeft);
        press(&mut session, EditorKey::ExtendLeft);
        press(&mut session, EditorKey::ExtendLeft);
        assert_eq!(selected(&session), vec![(0, 5), (0, 6)]);
        assert_eq!(
            press(&mut session, EditorKey::ExtendString),
            KeyEffect::Nothing
        );
        assert_eq!(selected(&session), vec![(0, 5), (0, 6)]);
    }

    #[test]
    fn extending_from_the_append_point_takes_the_neighbouring_beat() {
        let mut session = session();
        let append = session.cursor_at(3, 4, None);
        session.set_cursor(append);
        press(&mut session, EditorKey::ExtendRight);
        assert_eq!(selected(&session), vec![(4, 0)]);

        session.set_cursor(append);
        press(&mut session, EditorKey::ExtendLeft);
        assert_eq!(selected(&session), vec![(3, 3)]);
    }

    #[test]
    fn a_range_end_on_the_append_point_takes_the_beat_before_it() {
        let mut session = session();
        drag(&mut session, (3, 3), (3, 4));
        assert_eq!(selected(&session), vec![(3, 3)]);
        assert_eq!(session.cursor().pos, Fraction::new(3, 4));
    }

    #[test]
    fn plain_arrows_and_escape_collapse_the_selection() {
        for key in [
            EditorKey::Left,
            EditorKey::Right,
            EditorKey::Up,
            EditorKey::Down,
            EditorKey::ClearSelection,
        ] {
            let mut session = session();
            press(&mut session, EditorKey::ExtendRight);
            press(&mut session, key);
            assert_eq!(session.selection(), None, "{key:?}");
        }
        assert_eq!(
            press(&mut session(), EditorKey::ClearSelection),
            KeyEffect::Nothing
        );
    }

    #[test]
    fn select_all_takes_every_beat_of_the_voice() {
        let mut session = session();
        press(&mut session, EditorKey::SelectAll);
        let beats: usize = session.document().song().tracks[0]
            .bars
            .iter()
            .map(|bar| bar.voices[0].beats.len())
            .sum();
        assert_eq!(selected(&session).len(), beats);

        let mut empty = EditorSession::new(Document::new(new_document_song()));
        assert_eq!(press(&mut empty, EditorKey::SelectAll), KeyEffect::Nothing);
        assert_eq!(empty.selection(), None);
    }

    #[test]
    fn shortening_leaves_a_rest_after_each_beat_as_one_step() {
        let mut session = session();
        drag(&mut session, (0, 0), (0, 3));
        press(&mut session, EditorKey::NoteLength(5));
        let mut expected = vec![sixteenth(); 8];
        expected.extend([eighth(); 4]);
        assert_eq!(durations(&session, 0), expected);
        let history = session.document().history();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].label, "Set 4 beats to 1/16");
        press(&mut session, EditorKey::Undo);
        assert_eq!(
            session.document().song().tracks[0].bars[0],
            sample_song().tracks[0].bars[0]
        );
        assert_eq!(selected(&session).len(), 4);
    }

    #[test]
    fn lengthening_applies_left_to_right_and_skips_beats_it_wrote_over() {
        let mut session = session();
        drag(&mut session, (0, 0), (0, 3));
        press(&mut session, EditorKey::NoteLength(3));
        let quarter = Fraction::new(1, 4);
        // Beat 1 covers beat 2 and beat 3 covers beat 4; the rest of the bar stays.
        assert_eq!(
            durations(&session, 0),
            vec![quarter, quarter, eighth(), eighth(), eighth(), eighth()]
        );
        assert_eq!(session.document().history().len(), 1);
        assert_eq!(selected(&session), vec![(0, 0), (0, 1)]);
    }

    #[test]
    fn halve_changes_each_beat_from_its_own_length() {
        let mut session = session();
        drag(&mut session, (0, 0), (0, 1));
        press(&mut session, EditorKey::Halve);
        assert_eq!(durations(&session, 0)[..4], [sixteenth(); 4]);
        assert_eq!(session.document().history()[0].label, "Halve 2 beats");
    }

    #[test]
    fn rest_and_delete_clear_every_selected_beat_once() {
        for key in [EditorKey::Delete, EditorKey::Rest] {
            let mut session = session();
            drag(&mut session, (0, 0), (0, 2));
            press(&mut session, key);
            let beats = &session.document().song().tracks[0].bars[0].voices[0].beats;
            assert!(
                beats[..3]
                    .iter()
                    .all(|beat| beat.content.notes().next().is_none())
            );
            assert!(beats[3].content.notes().next().is_some());
            assert_eq!(session.document().history().len(), 1, "{key:?}");
            assert_eq!(press(&mut session, key), KeyEffect::Nothing);
            assert_eq!(session.document().history().len(), 1, "{key:?}");
        }
    }

    #[test]
    fn tie_ties_what_has_a_source_then_unties_all_of_it() {
        let mut session = EditorSession::new(Document::new(new_document_song()));
        for key in [
            EditorKey::Digit(3),
            EditorKey::Right,
            EditorKey::Digit(3),
            EditorKey::Right,
            EditorKey::Digit(3),
            EditorKey::SelectAll,
        ] {
            press(&mut session, key);
        }
        let tied = |session: &EditorSession| -> Vec<bool> {
            session.document().song().tracks[0].bars[0].voices[0]
                .beats
                .iter()
                .map(|beat| beat.content.notes().next().expect("a note").tied)
                .collect()
        };
        press(&mut session, EditorKey::Tie);
        assert_eq!(tied(&session), vec![false, true, true]);
        press(&mut session, EditorKey::Tie);
        assert_eq!(tied(&session), vec![false, false, false]);
        assert_eq!(session.document().history().len(), 5);
    }

    #[test]
    fn a_digit_writes_at_the_cursor_and_drops_the_selection() {
        let mut session = session();
        drag(&mut session, (0, 2), (0, 0));
        press(&mut session, EditorKey::Digit(3));
        assert_eq!(session.selection(), None);
        let beat = &session.document().song().tracks[0].bars[0].voices[0].beats[0];
        assert!(
            beat.content
                .notes()
                .any(|note| note.fret == Fret::Number(3))
        );
    }

    #[test]
    fn extending_keeps_the_anchor_and_placing_the_cursor_drops_the_selection() {
        let mut session = session();
        session.set_cursor(session.cursor_at(0, 1, Some(4)));
        session.extend_to(session.cursor_at(0, 3, Some(2)));
        assert_eq!(selected(&session), vec![(0, 1), (0, 2), (0, 3)]);
        assert_eq!(session.cursor().string, 2);
        session.extend_to(session.cursor_at(0, 0, None));
        assert_eq!(selected(&session), vec![(0, 0), (0, 1)]);
        session.set_cursor(session.cursor_at(0, 0, None));
        assert_eq!(session.selection(), None);
    }

    #[test]
    fn agent_edits_keep_the_selection_on_existing_beats_or_drop_it() {
        let delete = |session: &mut EditorSession, bar| {
            let command = Command::DeleteBars(DeleteBars { bar, count: 1 });
            session
                .edit_document(|document| document.apply(Author::Agent, "delete", &command))
                .expect("delete a bar");
        };
        let mut session = session();
        drag(&mut session, (6, 0), (7, 0));
        delete(&mut session, 8);
        assert_eq!(session.selection(), None);

        drag(&mut session, (0, 0), (0, 1));
        delete(&mut session, 5);
        assert_eq!(selected(&session), vec![(0, 0), (0, 1)]);
    }

    #[test]
    fn tie_on_a_selection_passes_over_a_tie_without_a_source() {
        let mut session = EditorSession::new(Document::new(new_document_song()));
        for key in [
            EditorKey::Digit(3),
            EditorKey::Right,
            EditorKey::Digit(3),
            EditorKey::Tie,
            EditorKey::Right,
            EditorKey::Digit(5),
            EditorKey::Right,
            EditorKey::Digit(5),
            EditorKey::Left,
            EditorKey::Left,
            EditorKey::Left,
            EditorKey::Delete,
            EditorKey::SelectAll,
            EditorKey::Tie,
        ] {
            press(&mut session, key);
        }
        let tied: Vec<bool> = session.document().song().tracks[0].bars[0].voices[0]
            .beats
            .iter()
            .filter_map(|beat| Some(beat.content.notes().next()?.tied))
            .collect();
        assert_eq!(tied, [true, false, true]);
    }

    #[test]
    fn length_keys_keep_the_tuplet_of_each_beat() {
        let mut session = EditorSession::new(Document::new(new_document_song()));
        for key in [
            EditorKey::NoteLength(4),
            EditorKey::Digit(1),
            EditorKey::Right,
            EditorKey::Digit(2),
            EditorKey::Right,
            EditorKey::Digit(3),
        ] {
            press(&mut session, key);
        }
        let make = Command::MakeTuplet(crate::MakeTuplet {
            at: Cursor::START.beat_position(),
            to_pos: Fraction::new(1, 4),
            tuplet: crate::Tuplet::TRIPLET,
        });
        session
            .edit_document(|document| document.apply(Author::User, "Triplet", &make))
            .unwrap();
        let first = |session: &EditorSession| {
            let duration = session.document().song().tracks[0].bars[0].voices[0].beats[0].duration;
            (duration.base, duration.dots, duration.tuplets.depth())
        };
        for (key, base, dots) in [
            (EditorKey::Halve, sixteenth(), 0),
            (EditorKey::Double, eighth(), 0),
            (EditorKey::Dot, eighth(), 1),
            (EditorKey::NoteLength(5), sixteenth(), 0),
        ] {
            session.set_cursor(Cursor::START);
            press(&mut session, key);
            assert_eq!(first(&session), (base, dots, 1), "{key:?}");
        }
        press(&mut session, EditorKey::SelectAll);
        press(&mut session, EditorKey::NoteLength(4));
        assert_eq!(first(&session), (eighth(), 0, 1));
        assert_eq!(session.note_value(), NoteValue::plain(8));
    }

    #[test]
    fn deleting_a_bar_before_the_selection_drops_it() {
        let mut session = session();
        drag(&mut session, (4, 0), (4, 1));
        let command = Command::DeleteBars(DeleteBars { bar: 1, count: 1 });
        session
            .edit_document(|document| document.apply(Author::Agent, "delete", &command))
            .unwrap();
        assert_eq!(session.selection(), None);
    }
}
