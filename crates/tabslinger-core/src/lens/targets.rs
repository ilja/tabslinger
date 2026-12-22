//! The notes and beats a lens or a technique tile works on: every one of the selection, or
//! the note and beat under the cursor.

use crate::{
    Address, Bar, BarId, Barre, Beat, BeatContent, BeatPosition, Cursor, Document, EditorSession,
    Fraction, Fret, Note, Ottava, RangeEnd, Song, Sounds, Swell, Track, TrackId, TrackSound, Wah,
    next_note, tuplet_groups,
};

/// The track and bar of a target, by id: numbers name other music after an edit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Home {
    track: TrackId,
    bar: BarId,
}

impl Home {
    fn of(document: &Document, address: Address) -> Option<Self> {
        Some(Self {
            track: document.track_id(address.track)?,
            bar: document.bar_id(address.bar)?,
        })
    }

    /// `at` with the numbers its track and bar have now; None when one is gone.
    fn now(self, document: &Document, at: BeatPosition) -> Option<BeatPosition> {
        let number = |index: usize| u32::try_from(index + 1).expect("index fits u32");
        Some(BeatPosition {
            track: number(document.track_index(self.track)?),
            bar: number(document.bar_index(self.bar)?),
            ..at
        })
    }
}

/// A note to work on.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TargetNote {
    pub at: BeatPosition,
    pub note: Note,
    /// A later note on the same string follows in the voice.
    pub next_note: bool,
    home: Home,
}

impl TargetNote {
    /// A muted string has no pitch to bend or to ring.
    pub fn pitched(&self) -> bool {
        self.note.fret != Fret::Muted
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TargetBeat {
    pub at: BeatPosition,
    pub beat: Beat,
    /// Where the later beats of the bar start, in this voice.
    pub later: Vec<Fraction>,
    /// Where the innermost tuplet group of the beat starts.
    pub tuplet_start: Option<Fraction>,
    /// The sound mark at this instant, in any voice.
    pub sound_mark: Option<TrackSound>,
    /// What the track sounds like here.
    pub sound: TrackSound,
    /// The barre, octave sign, swell and wah mark on the staff at this instant, from any voice.
    pub staff_barre: Option<Barre>,
    pub staff_octave: Option<Ottava>,
    pub staff_swell: Option<Swell>,
    pub staff_wah: Option<Wah>,
    home: Home,
}

impl TargetBeat {
    pub fn plays(&self) -> bool {
        self.beat.content != BeatContent::Rest
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LensTargets {
    pub notes: Vec<TargetNote>,
    pub beats: Vec<TargetBeat>,
    pub selection: bool,
    /// Where the cursor was: its note and beat lead, when they are among the targets.
    cursor: Option<(BeatPosition, u8)>,
}

impl LensTargets {
    pub fn of(session: &EditorSession) -> Self {
        let document = session.document();
        let cursor = session.cursor();
        let selection = session.selection().is_some();
        let addresses: Vec<Address> = if selection {
            session.selected_beats().collect()
        } else {
            vec![session.cursor_address()]
        };
        let mut targets = Self {
            notes: Vec::new(),
            beats: Vec::new(),
            selection,
            cursor: Some((cursor.beat_position(), cursor.string)),
        };
        // Every address is in the cursor's track.
        let track = document.song().tracks.get(cursor.track);
        if let Some(sounds) = track.map(Track::sounds) {
            for address in addresses {
                targets.take(document, &sounds, address, cursor.string);
            }
        }
        targets
    }

    fn take(&mut self, document: &Document, sounds: &Sounds, address: Address, cursor_string: u8) {
        let song = document.song();
        let Some(home) = Home::of(document, address) else {
            return;
        };
        let Some(bars) = song.tracks.get(address.track).map(|track| &track.bars) else {
            return;
        };
        let Some(voice) = bars
            .get(address.bar)
            .and_then(|bar| bar.voices.get(address.voice))
        else {
            return;
        };
        let Some(beat) = voice.beats.get(address.beat) else {
            return;
        };
        let at = position(address, bars);
        for note in beat.content.notes() {
            if self.selection || note.string == cursor_string {
                self.notes.push(TargetNote {
                    at,
                    note,
                    next_note: has_next(bars, address, note.string),
                    home,
                });
            }
        }
        let track = &song.tracks[address.track];
        self.beats
            .push(target_beat(track, sounds, address, at, home));
    }

    /// The last beat of a selection, as a command names the end of a range.
    pub fn selection_end(&self) -> Option<RangeEnd> {
        let last = self.beats.last().filter(|_| self.selection)?;
        Some(RangeEnd {
            bar: last.at.bar,
            pos: last.at.pos,
        })
    }

    /// The note the lens shows: the one under the cursor, else the first.
    pub fn note(&self) -> Option<&TargetNote> {
        let under = self.cursor.and_then(|(at, string)| {
            self.notes
                .iter()
                .find(|target| target.at == at && target.note.string == string)
        });
        under.or_else(|| self.notes.first())
    }

    /// The string the cursor was on.
    pub fn cursor_string(&self) -> u8 {
        self.cursor.map_or(1, |(_, string)| string)
    }

    /// The beat the lens shows: the one under the cursor, else the first.
    pub fn beat(&self) -> Option<&TargetBeat> {
        let under = self
            .cursor
            .and_then(|(at, _)| self.beats.iter().find(|target| target.at == at));
        under.or_else(|| self.beats.first())
    }

    /// The same notes and beats as `document` has them now, followed to the track and bar
    /// they moved to. A note that lost its fret or its place drops out, and so does a beat
    /// that plays other notes or lasts another time; None when the one the lens shows is
    /// gone.
    pub fn reread(&self, document: &Document) -> Option<Self> {
        let song = document.song();
        let shown_note = self
            .note()
            .map(|target| (target.home, target.at.pos, target.note.string));
        let shown_beat = self.beat().map(|target| (target.home, target.at.pos))?;
        // The targets share a track; its sounds are read once.
        let mut read: Option<(usize, Sounds)> = None;
        let beats: Vec<TargetBeat> = self
            .beats
            .iter()
            .filter_map(|target| {
                let at = target.home.now(document, target.at)?;
                let (address, _) = locate(song, at)?;
                let track = &song.tracks[address.track];
                if read.as_ref().is_none_or(|read| read.0 != address.track) {
                    read = Some((address.track, track.sounds()));
                }
                let sounds = &read.as_ref().expect("just read").1;
                let now = target_beat(track, sounds, address, at, target.home);
                same_beat(&target.beat, &now.beat).then_some(now)
            })
            .collect();
        let notes: Vec<TargetNote> = self
            .notes
            .iter()
            .filter_map(|target| {
                let at = target.home.now(document, target.at)?;
                let (address, bars) = locate(song, at)?;
                let beat = &bars[address.bar].voices[address.voice].beats[address.beat];
                let string = target.note.string;
                let note = beat
                    .content
                    .notes()
                    .find(|note| note.string == string && note.fret == target.note.fret)?;
                Some(TargetNote {
                    at,
                    note,
                    next_note: has_next(bars, address, string),
                    home: target.home,
                })
            })
            .collect();
        let has_beat = beats
            .iter()
            .any(|target| (target.home, target.at.pos) == shown_beat);
        let has_note = shown_note.is_none_or(|shown| {
            notes
                .iter()
                .any(|target| (target.home, target.at.pos, target.note.string) == shown)
        });
        let cursor = self.cursor.and_then(|(at, string)| {
            let under = self.beats.iter().find(|target| target.at == at)?;
            Some((under.home.now(document, at)?, string))
        });
        (has_beat && has_note).then_some(Self {
            notes,
            beats,
            selection: self.selection,
            cursor,
        })
    }
}

/// `now` still plays the notes of `before`, for as long. Marks and added notes may differ.
fn same_beat(before: &Beat, now: &Beat) -> bool {
    let rest = |beat: &Beat| beat.content == BeatContent::Rest;
    before.duration == now.duration
        && rest(before) == rest(now)
        && before.content.notes().all(|note| {
            now.content
                .notes()
                .any(|other| (other.string, other.fret) == (note.string, note.fret))
        })
}

fn target_beat(
    track: &Track,
    sounds: &Sounds,
    address: Address,
    at: BeatPosition,
    home: Home,
) -> TargetBeat {
    let voice = &track.bars[address.bar].voices[address.voice];
    let starts = voice.starts();
    let tuplet_start = tuplet_groups(voice)
        .into_iter()
        .filter(|group| (group.first_beat..=group.last_beat).contains(&address.beat))
        .max_by_key(|group| group.level)
        .map(|group| starts[group.first_beat]);
    TargetBeat {
        at,
        beat: voice.beats[address.beat].clone(),
        later: starts[address.beat + 1..].to_vec(),
        tuplet_start,
        sound_mark: sounds
            .marks(address.bar)
            .iter()
            .find(|mark| mark.0 == at.pos)
            .map(|mark| mark.1),
        sound: sounds.at(address.bar, at.pos),
        staff_barre: track.bars[address.bar].barre_at(at.pos),
        staff_octave: track.bars[address.bar].octave_at(at.pos),
        staff_swell: track.bars[address.bar].swell_at(at.pos),
        staff_wah: track.bars[address.bar].wah_at(at.pos),
        home,
    }
}

fn has_next(bars: &[Bar], address: Address, string: u8) -> bool {
    next_note(bars, address.bar, address.voice, address.beat, string).is_some()
}

/// The command position of the beat at `address`.
fn position(address: Address, bars: &[Bar]) -> BeatPosition {
    Cursor {
        track: address.track,
        bar: address.bar,
        voice: address.voice,
        pos: bars[address.bar].voices[address.voice].starts()[address.beat],
        string: 1,
    }
    .beat_position()
}

/// The address of the beat that starts at `at`, with its track's bars.
fn locate(song: &Song, at: BeatPosition) -> Option<(Address, &[Bar])> {
    let index = |number: u32| usize::try_from(number.checked_sub(1)?).ok();
    let (track, bar, voice) = (index(at.track)?, index(at.bar)?, index(at.voice)?);
    let bars = &song.tracks.get(track)?.bars;
    let beat = bars.get(bar)?.voices.get(voice)?.beat_at(at.pos)?;
    let address = Address {
        track,
        bar,
        voice,
        beat,
        string: None,
    };
    Some((address, bars))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Author, Command, DeleteNote, Document, Fraction, NotePosition, SetNote, sample_song,
    };

    fn session(bar: usize, pos: Fraction, string: u8) -> EditorSession {
        let mut session = EditorSession::new(Document::new(sample_song()));
        session.set_cursor(Cursor {
            track: 0,
            bar,
            voice: 0,
            pos,
            string,
        });
        session
    }

    #[test]
    fn without_a_selection_the_cursor_note_is_the_target() {
        let targets = LensTargets::of(&session(5, Fraction::new(1, 4), 2));
        assert_eq!(targets.notes.len(), 1);
        assert_eq!(targets.note().expect("a note").note.fret, Fret::Number(10));
        assert_eq!(targets.beats.len(), 1);
    }

    #[test]
    fn a_selection_takes_every_note_and_leads_with_the_cursor_one() {
        let mut session = session(1, Fraction::ZERO, 2);
        let anchor = session.cursor();
        session.select_range(anchor, session.cursor_at(1, 1, None));
        let targets = LensTargets::of(&session);
        assert_eq!(targets.beats.len(), 2);
        assert_eq!(targets.notes.len(), 5);
        // The cursor is on the focus end, where string 2 is empty.
        assert_eq!(targets.note().expect("a note").note.string, 5);
    }

    #[test]
    fn rereading_follows_marks_and_ends_when_the_note_goes() {
        let session = session(5, Fraction::new(1, 4), 2);
        let targets = LensTargets::of(&session);
        let reread = |command: Option<&Command>| {
            let mut document = Document::new(sample_song());
            if let Some(command) = command {
                document
                    .apply(Author::Agent, "Agent", command)
                    .expect("the command applies");
            }
            targets.reread(&document)
        };
        assert_eq!(reread(None), Some(targets.clone()));

        let at = NotePosition {
            beat: targets.beats[0].at,
            string: 2,
        };
        let replaced = Command::SetNote(SetNote {
            at,
            fret: Fret::Number(3),
        });
        assert_eq!(reread(Some(&replaced)), None);
        let deleted = Command::DeleteNote(DeleteNote { at });
        assert_eq!(reread(Some(&deleted)), None);
    }
}
