//! Running one editing command on a song.

mod refinger;
mod settings;

use serde::ser::SerializeMap;

use crate::{
    Address, Bar, Beat, BeatContent, BeatPosition, ClearRange, Command, CommandError, DeleteBars,
    DeleteBeat, DeleteNote, Duration, Fraction, Fret, InsertBars, MAX_BARS, MAX_FRET, MAX_VOICES,
    MasterBar, Note, NoteInput, NotePosition, STRING_COUNT, SetDuration, SetNote, SetTie, Song,
    Voice, WriteBeat, fill_durations, tie_source,
};

/// What one command did, before history.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Applied {
    /// Beats written, in order, including barline remainders. Gap rests are not listed.
    pub created: Vec<BeatPosition>,
    pub replaced: Vec<Replaced>,
    /// Notes a retune with `keep: "pitches"` could not place: they kept their fret, so they
    /// sound different.
    pub unfit: Vec<NotePosition>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Replaced {
    /// A whole beat an overlapping write removed.
    Beat { at: BeatPosition, beat: Beat },
    /// A note `set_note` overwrote ("replaced fret 7 on string 2").
    Note { at: NotePosition, note: Note },
}

impl serde::Serialize for Replaced {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(2))?;
        match self {
            Replaced::Beat { at, beat } => {
                map.serialize_entry("at", at)?;
                map.serialize_entry("was", &crate::beat_text(beat))?;
            }
            Replaced::Note { at, note } => {
                map.serialize_entry("at", at)?;
                let was = match note.fret {
                    Fret::Number(fret) => format!("fret {fret}"),
                    Fret::Muted => "fret x".to_string(),
                };
                map.serialize_entry("was", &was)?;
            }
        }
        map.end()
    }
}

/// Run `command` on `song`. On error `song` may be partly changed: run it on a working copy
/// (Document does).
pub fn execute(song: &mut Song, command: &Command) -> Result<Applied, CommandError> {
    match command {
        Command::WriteBeat(command) => execute_write_beat(song, command),
        Command::SetNote(command) => execute_set_note(song, command),
        Command::DeleteNote(command) => execute_delete_note(song, command),
        Command::SetDuration(command) => execute_set_duration(song, command),
        Command::DeleteBeat(command) => execute_delete_beat(song, command),
        Command::SetTie(command) => execute_set_tie(song, command),
        Command::InsertBars(command) => execute_insert_bars(song, command),
        Command::DeleteBars(command) => execute_delete_bars(song, command),
        Command::ClearRange(command) => execute_clear_range(song, command),
        Command::SetSongInfo(command) => settings::set_song_info(song, command),
        Command::SetTempo(command) => settings::set_tempo(song, command),
        Command::SetKey(command) => settings::set_key(song, command),
        Command::SetTimeSignature(command) => settings::set_time_signature(song, command),
        Command::SetSection(command) => settings::set_section(song, command),
        Command::SetTrack(command) => settings::set_track(song, command),
    }
}

#[derive(Clone, Copy)]
struct PieceLocation {
    bar: usize,
    start: Fraction,
    duration: Duration,
}

fn track_index(song: &Song, track: u32) -> Result<usize, CommandError> {
    let Some(index) = track
        .checked_sub(1)
        .and_then(|value| usize::try_from(value).ok())
    else {
        return Err(CommandError::NoTrack { track });
    };
    if index >= song.tracks.len() {
        return Err(CommandError::NoTrack { track });
    }
    Ok(index)
}

fn bar_index(song: &Song, track: usize, bar: u32) -> Result<usize, CommandError> {
    let bars = song.tracks[track].bars.len();
    let Some(index) = bar
        .checked_sub(1)
        .and_then(|value| usize::try_from(value).ok())
    else {
        return Err(CommandError::NoBar { bar, bars });
    };
    if index >= bars {
        return Err(CommandError::NoBar { bar, bars });
    }
    Ok(index)
}

fn voice_index(voice: u32) -> Result<usize, CommandError> {
    if !(1..=MAX_VOICES).contains(&voice) {
        return Err(CommandError::NoVoice { voice });
    }
    Ok(usize::try_from(voice - 1).expect("voice index fits usize"))
}

fn resolve_bar_voice(song: &Song, at: BeatPosition) -> Result<(usize, usize, usize), CommandError> {
    let track = track_index(song, at.track)?;
    let bar = bar_index(song, track, at.bar)?;
    let voice = voice_index(at.voice)?;
    Ok((track, bar, voice))
}

fn validate_string(string: u8) -> Result<(), CommandError> {
    if (1..=STRING_COUNT).contains(&string) {
        Ok(())
    } else {
        Err(CommandError::InvalidString { string })
    }
}

fn validate_fret(fret: u8) -> Result<(), CommandError> {
    if fret <= MAX_FRET {
        Ok(())
    } else {
        Err(CommandError::InvalidFret { fret })
    }
}

fn validate_notes(notes: &[NoteInput]) -> Result<(), CommandError> {
    let mut seen = [false; STRING_COUNT as usize + 1];
    for note in notes {
        validate_string(note.string)?;
        validate_fret(note.fret)?;
        let slot = &mut seen[usize::from(note.string)];
        if *slot {
            return Err(CommandError::DuplicateString {
                string: note.string,
            });
        }
        *slot = true;
    }
    Ok(())
}

fn validate_pos(
    bars: &[MasterBar],
    bar: usize,
    bar_number: u32,
    pos: Fraction,
) -> Result<(), CommandError> {
    if !pos.is_on_time_grid() {
        return Err(CommandError::InvalidPos {
            bar: bar_number,
            pos,
        });
    }
    let meter = bars[bar].meter.length();
    if pos < Fraction::ZERO || pos >= meter {
        return Err(CommandError::PosOutsideBar {
            bar: bar_number,
            pos,
            length: meter,
        });
    }
    Ok(())
}

fn notes_content(notes: &[NoteInput]) -> BeatContent {
    let mut notes = notes
        .iter()
        .map(|&input| Note::new(input.string, Fret::Number(input.fret)));
    let Some(first) = notes.next() else {
        return BeatContent::Rest;
    };
    BeatContent::Notes {
        first,
        others: notes.collect(),
    }
}

fn tied_content(content: &BeatContent) -> BeatContent {
    match content {
        BeatContent::Rest => BeatContent::Rest,
        BeatContent::Notes { first, others } => BeatContent::Notes {
            first: Note {
                tied: true,
                ..*first
            },
            others: others
                .iter()
                .map(|&note| Note { tied: true, ..note })
                .collect(),
        },
    }
}

fn no_beat_at(at: BeatPosition, bar: &Bar, voice: usize) -> CommandError {
    let starts = bar.voices.get(voice).map_or_else(Vec::new, Voice::starts);
    CommandError::NoBeatAt {
        bar: at.bar,
        pos: at.pos,
        voice: at.voice,
        starts,
    }
}

fn find_beat(bar: &Bar, voice: usize, pos: Fraction) -> Option<usize> {
    bar.voices.get(voice)?.beat_at(pos)
}

fn position(track: u32, bar: usize, voice: u32, pos: Fraction) -> BeatPosition {
    BeatPosition {
        track,
        bar: u32::try_from(bar).expect("bar index fits u32") + 1,
        voice,
        pos,
    }
}

fn plan_pieces(
    bars: &[MasterBar],
    bar: usize,
    pos: Fraction,
    duration: Duration,
) -> Result<Vec<PieceLocation>, CommandError> {
    let meter = bars[bar].meter.length();
    let length = duration.length();
    if pos + length <= meter {
        return Ok(vec![PieceLocation {
            bar,
            start: pos,
            duration,
        }]);
    }
    let mut pieces = Vec::new();
    let mut cursor = pos;
    for piece_duration in fill_durations(pos, meter - pos) {
        pieces.push(PieceLocation {
            bar,
            start: cursor,
            duration: piece_duration,
        });
        cursor = cursor + piece_duration.length();
    }
    let mut tail = pos + length - meter;
    let mut next_bar = bar + 1;
    while tail > Fraction::ZERO {
        let Some(next) = bars.get(next_bar) else {
            return Err(CommandError::NoNextBar {
                bar: u32::try_from(next_bar).expect("bar index fits u32"),
            });
        };
        let next_meter = next.meter.length();
        let chunk = if tail <= next_meter { tail } else { next_meter };
        let mut cursor = Fraction::ZERO;
        for piece_duration in fill_durations(Fraction::ZERO, chunk) {
            pieces.push(PieceLocation {
                bar: next_bar,
                start: cursor,
                duration: piece_duration,
            });
            cursor = cursor + piece_duration.length();
        }
        if tail <= next_meter {
            break;
        }
        tail = tail - next_meter;
        next_bar += 1;
    }
    Ok(pieces)
}

fn ensure_voice(bar: &mut Bar, voice: usize) {
    while bar.voices.len() <= voice {
        bar.voices.push(Voice { beats: Vec::new() });
    }
}

struct Placement<'a> {
    song: &'a mut Song,
    track: usize,
    voice: usize,
    track_number: u32,
    voice_number: u32,
    applied: Applied,
}

impl Placement<'_> {
    fn place(
        &mut self,
        bar_index: usize,
        start: Fraction,
        duration: Duration,
        content: BeatContent,
    ) {
        let bar = &mut self.song.tracks[self.track].bars[bar_index];
        ensure_voice(bar, self.voice);
        let voice = &mut bar.voices[self.voice];
        let total = voice.length();
        if start > total {
            for gap in fill_durations(total, start - total) {
                voice.beats.push(Beat {
                    duration: gap,
                    content: BeatContent::Rest,
                });
            }
        }
        let end = start + duration.length();
        let starts = voice.starts();
        let ends: Vec<Fraction> = voice
            .beats
            .iter()
            .enumerate()
            .map(|(index, beat)| starts[index] + beat.duration.length())
            .collect();
        let overlap: Vec<usize> = (0..voice.beats.len())
            .filter(|&index| starts[index] < end && ends[index] > start)
            .collect();
        let new_beat = Beat { duration, content };
        if overlap.is_empty() {
            voice.beats.push(new_beat);
        } else {
            let first = overlap[0];
            let last = *overlap.last().expect("overlap is non-empty");
            let left: Vec<Beat> = fill_durations(starts[first], start - starts[first])
                .into_iter()
                .map(|gap| Beat {
                    duration: gap,
                    content: BeatContent::Rest,
                })
                .collect();
            let right: Vec<Beat> = fill_durations(end, ends[last] - end)
                .into_iter()
                .map(|gap| Beat {
                    duration: gap,
                    content: BeatContent::Rest,
                })
                .collect();
            for &index in &overlap {
                self.applied.replaced.push(Replaced::Beat {
                    at: position(
                        self.track_number,
                        bar_index,
                        self.voice_number,
                        starts[index],
                    ),
                    beat: voice.beats[index].clone(),
                });
            }
            let mut replacement = Vec::with_capacity(left.len() + 1 + right.len());
            replacement.extend(left);
            replacement.push(new_beat);
            replacement.extend(right);
            voice.beats.splice(first..=last, replacement);
        }
        self.applied.created.push(position(
            self.track_number,
            bar_index,
            self.voice_number,
            start,
        ));
    }
}

fn apply_pieces(
    song: &mut Song,
    track: usize,
    voice: usize,
    track_number: u32,
    voice_number: u32,
    pieces: &[PieceLocation],
    content: &BeatContent,
) -> Applied {
    let mut placement = Placement {
        song,
        track,
        voice,
        track_number,
        voice_number,
        applied: Applied::default(),
    };
    for (index, piece) in pieces.iter().enumerate() {
        let piece_content = if index == 0 {
            content.clone()
        } else {
            tied_content(content)
        };
        placement.place(piece.bar, piece.start, piece.duration, piece_content);
    }
    placement.applied
}

fn execute_write_beat(song: &mut Song, command: &WriteBeat) -> Result<Applied, CommandError> {
    let (track, bar, voice) = resolve_bar_voice(song, command.at)?;
    validate_pos(&song.bars, bar, command.at.bar, command.at.pos)?;
    validate_notes(&command.notes)?;
    let duration = command.value.duration()?;
    let pieces = plan_pieces(&song.bars, bar, command.at.pos, duration)?;
    let content = notes_content(&command.notes);
    Ok(apply_pieces(
        song,
        track,
        voice,
        command.at.track,
        command.at.voice,
        &pieces,
        &content,
    ))
}

fn execute_set_duration(song: &mut Song, command: &SetDuration) -> Result<Applied, CommandError> {
    let (track, bar, voice) = resolve_bar_voice(song, command.at)?;
    validate_pos(&song.bars, bar, command.at.bar, command.at.pos)?;
    let Some(beat_index) = find_beat(&song.tracks[track].bars[bar], voice, command.at.pos) else {
        return Err(no_beat_at(command.at, &song.tracks[track].bars[bar], voice));
    };
    let duration = command.value.duration()?;
    let pieces = plan_pieces(&song.bars, bar, command.at.pos, duration)?;
    let content = song.tracks[track].bars[bar].voices[voice].beats[beat_index]
        .content
        .clone();
    let mut applied = apply_pieces(
        song,
        track,
        voice,
        command.at.track,
        command.at.voice,
        &pieces,
        &content,
    );
    applied
        .replaced
        .retain(|replaced| !matches!(replaced, Replaced::Beat { at, .. } if *at == command.at));
    Ok(applied)
}

fn execute_delete_beat(song: &mut Song, command: &DeleteBeat) -> Result<Applied, CommandError> {
    let (track, bar, voice) = resolve_bar_voice(song, command.at)?;
    let bar_data = &mut song.tracks[track].bars[bar];
    let Some(beat_index) = find_beat(bar_data, voice, command.at.pos) else {
        return Err(no_beat_at(command.at, bar_data, voice));
    };
    let beat = &mut bar_data.voices[voice].beats[beat_index];
    if beat.content == BeatContent::Rest {
        return Ok(Applied::default());
    }
    let previous = beat.clone();
    beat.content = BeatContent::Rest;
    Ok(Applied {
        created: Vec::new(),
        unfit: Vec::new(),
        replaced: vec![Replaced::Beat {
            at: command.at,
            beat: previous,
        }],
    })
}

fn execute_set_note(song: &mut Song, command: &SetNote) -> Result<Applied, CommandError> {
    let (track, bar, voice) = resolve_bar_voice(song, command.at.beat)?;
    let bar_data = &mut song.tracks[track].bars[bar];
    let Some(beat_index) = find_beat(bar_data, voice, command.at.beat.pos) else {
        return Err(no_beat_at(command.at.beat, bar_data, voice));
    };
    validate_string(command.at.string)?;
    validate_fret(command.fret)?;
    let beat = &mut bar_data.voices[voice].beats[beat_index];
    let new_note = Note::new(command.at.string, Fret::Number(command.fret));
    let mut replaced = Vec::new();
    if beat.content == BeatContent::Rest {
        beat.content = BeatContent::Notes {
            first: new_note,
            others: Vec::new(),
        };
    } else if let BeatContent::Notes { first, others } = &mut beat.content {
        if first.string == command.at.string {
            let previous = *first;
            replaced.push(Replaced::Note {
                at: command.at,
                note: previous,
            });
            *first = new_note;
        } else if let Some(note) = others
            .iter_mut()
            .find(|note| note.string == command.at.string)
        {
            let previous = *note;
            replaced.push(Replaced::Note {
                at: command.at,
                note: previous,
            });
            *note = new_note;
        } else {
            others.push(new_note);
        }
    }
    Ok(Applied {
        created: Vec::new(),
        unfit: Vec::new(),
        replaced,
    })
}

fn execute_delete_note(song: &mut Song, command: &DeleteNote) -> Result<Applied, CommandError> {
    let beat_position = command.at.beat;
    let (track, bar, voice) = resolve_bar_voice(song, beat_position)?;
    let bar_data = &mut song.tracks[track].bars[bar];
    let Some(beat_index) = find_beat(bar_data, voice, beat_position.pos) else {
        return Err(no_beat_at(beat_position, bar_data, voice));
    };
    let beat = &mut bar_data.voices[voice].beats[beat_index];
    let mut become_rest = false;
    let removed = match &mut beat.content {
        BeatContent::Rest => false,
        BeatContent::Notes { first, others } => {
            if first.string == command.at.string {
                if others.is_empty() {
                    become_rest = true;
                } else {
                    *first = others.remove(0);
                }
                true
            } else if let Some(index) = others
                .iter()
                .position(|note| note.string == command.at.string)
            {
                others.remove(index);
                true
            } else {
                false
            }
        }
    };
    if !removed {
        return Err(CommandError::NoNoteAt {
            bar: beat_position.bar,
            pos: beat_position.pos,
            voice: beat_position.voice,
            string: command.at.string,
        });
    }
    if become_rest {
        beat.content = BeatContent::Rest;
    }
    Ok(Applied::default())
}

fn fret_token(fret: Fret) -> String {
    match fret {
        Fret::Number(number) => number.to_string(),
        Fret::Muted => "x".to_string(),
    }
}

fn execute_set_tie(song: &mut Song, command: &SetTie) -> Result<Applied, CommandError> {
    let beat_position = command.at.beat;
    let (track, bar, voice) = resolve_bar_voice(song, beat_position)?;
    let bars = &song.tracks[track].bars;
    let bar_data = &bars[bar];
    let Some(beat_index) = find_beat(bar_data, voice, beat_position.pos) else {
        return Err(no_beat_at(beat_position, bar_data, voice));
    };
    let note = bar_data.voices[voice].beats[beat_index]
        .content
        .notes()
        .find(|note| note.string == command.at.string);
    let Some(note) = note else {
        return Err(CommandError::NoNoteAt {
            bar: beat_position.bar,
            pos: beat_position.pos,
            voice: beat_position.voice,
            string: command.at.string,
        });
    };
    if command.tied {
        let address = Address {
            track,
            bar,
            voice,
            beat: beat_index,
            string: Some(command.at.string),
        };
        if tie_source(bars, address).is_none() {
            return Err(CommandError::NoTieSource {
                bar: beat_position.bar,
                pos: beat_position.pos,
                voice: beat_position.voice,
                string: command.at.string,
                fret: fret_token(note.fret),
            });
        }
    }
    let content = &mut song.tracks[track].bars[bar].voices[voice].beats[beat_index].content;
    if let BeatContent::Notes { first, others } = content {
        if first.string == command.at.string {
            first.tied = command.tied;
        } else if let Some(note) = others
            .iter_mut()
            .find(|note| note.string == command.at.string)
        {
            note.tied = command.tied;
        }
    }
    Ok(Applied::default())
}

fn execute_insert_bars(song: &mut Song, command: &InsertBars) -> Result<Applied, CommandError> {
    let bars = song.bars.len();
    let last_saturating = command.bar.saturating_add(command.count).saturating_sub(1);
    let Some(last) = command
        .bar
        .checked_add(command.count)
        .and_then(|value| value.checked_sub(1))
    else {
        return Err(CommandError::InvalidBarRange {
            first: command.bar,
            last: last_saturating,
            bars,
        });
    };
    let bar_limit = usize::try_from(MAX_BARS).expect("bar limit fits usize");
    let within_limit = usize::try_from(command.count)
        .ok()
        .and_then(|count| bars.checked_add(count))
        .is_some_and(|total| total <= bar_limit);
    let valid = command.count >= 1
        && command.bar >= 1
        && usize::try_from(command.bar).is_ok_and(|bar| bar <= bars + 1)
        && within_limit;
    if !valid {
        return Err(CommandError::InvalidBarRange {
            first: command.bar,
            last,
            bars,
        });
    }
    let index = usize::try_from(command.bar - 1).expect("validated bar index");
    let count = usize::try_from(command.count).expect("count fits usize");
    // The new bars carry on like the bar before them, or the bar after at the start.
    let copy = MasterBar {
        section: None,
        ..song.bars[index.saturating_sub(1)].clone()
    };
    song.bars
        .splice(index..index, std::iter::repeat_n(copy, count));
    for track in &mut song.tracks {
        track
            .bars
            .splice(index..index, std::iter::repeat_n(Bar::empty(), count));
    }
    Ok(Applied::default())
}

fn execute_delete_bars(song: &mut Song, command: &DeleteBars) -> Result<Applied, CommandError> {
    let bars = song.bars.len();
    let last_saturating = command.bar.saturating_add(command.count).saturating_sub(1);
    let Some(last) = command
        .bar
        .checked_add(command.count)
        .and_then(|value| value.checked_sub(1))
    else {
        return Err(CommandError::InvalidBarRange {
            first: command.bar,
            last: last_saturating,
            bars,
        });
    };
    let valid = command.count >= 1
        && command.bar >= 1
        && usize::try_from(last).is_ok_and(|last| last <= bars);
    if !valid {
        return Err(CommandError::InvalidBarRange {
            first: command.bar,
            last,
            bars,
        });
    }
    if command.bar == 1 && usize::try_from(command.count).ok() == Some(bars) {
        return Err(CommandError::CannotDeleteAllBars);
    }
    let start = usize::try_from(command.bar - 1).expect("validated bar index");
    let count = usize::try_from(command.count).expect("count fits usize");
    song.bars.drain(start..start + count);
    for track in &mut song.tracks {
        track.bars.drain(start..start + count);
    }
    Ok(Applied::default())
}

fn execute_clear_range(song: &mut Song, command: &ClearRange) -> Result<Applied, CommandError> {
    let track = track_index(song, command.track)?;
    let voice = voice_index(command.voice)?;
    let bars = song.tracks[track].bars.len();
    let valid = command.first_bar >= 1
        && command.first_bar <= command.last_bar
        && usize::try_from(command.last_bar).is_ok_and(|last| last <= bars);
    if !valid {
        return Err(CommandError::InvalidBarRange {
            first: command.first_bar,
            last: command.last_bar,
            bars,
        });
    }
    let first = usize::try_from(command.first_bar - 1).expect("validated first bar");
    let last = usize::try_from(command.last_bar - 1).expect("validated last bar");
    for bar in &mut song.tracks[track].bars[first..=last] {
        if let Some(voice) = bar.voices.get_mut(voice) {
            voice.beats.clear();
        }
    }
    Ok(Applied::default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Address, Author, BarRef, Beat, BeatContent, BeatPosition, ClearRange, Command,
        CommandError, DeleteBars, DeleteBeat, DeleteNote, Document, Duration, FillWarning,
        Fraction, Fret, InsertBars, MAX_BARS, Note, NoteInput, NotePosition, NoteValue, Replaced,
        SetDuration, SetNote, SetTie, TimeSignature, Touched, WriteBeat, new_document_song,
        sample_song, tie_source,
    };

    fn at(track: u32, bar: u32, voice: u32, pos: Fraction) -> BeatPosition {
        BeatPosition {
            track,
            bar,
            voice,
            pos,
        }
    }

    fn note_at(beat: BeatPosition, string: u8) -> NotePosition {
        NotePosition { beat, string }
    }

    fn write_cmd(at: BeatPosition, denominator: i64, notes: &[(u8, u8)]) -> Command {
        Command::WriteBeat(WriteBeat {
            at,
            value: NoteValue::plain(denominator),
            notes: notes
                .iter()
                .map(|&(string, fret)| NoteInput { string, fret })
                .collect(),
        })
    }

    fn error_of(command: Command) -> CommandError {
        let mut song = sample_song();
        execute(&mut song, &command).unwrap_err()
    }

    #[test]
    fn write_beat_into_empty_song_reports_created_and_warnings() {
        let mut doc = Document::new(new_document_song());
        let command = write_cmd(at(1, 1, 1, Fraction::ZERO), 8, &[(5, 9)]);
        let outcome = doc.apply(Author::User, "Write fret 9", &command).unwrap();
        assert!(outcome.changed);
        assert_eq!(outcome.revision, 1);
        assert_eq!(outcome.created, vec![at(1, 1, 1, Fraction::ZERO)]);
        assert!(outcome.replaced.is_empty());
        assert_eq!(
            outcome.warnings,
            vec![FillWarning {
                track: 1,
                bar: 1,
                voice: 1,
                delta: Fraction::new(-7, 8),
            }]
        );
        let beats = &doc.song().tracks[0].bars[0].voices[0].beats;
        assert_eq!(
            beats,
            &vec![Beat {
                duration: Duration::plain(8),
                content: BeatContent::Notes {
                    first: Note::new(5, Fret::Number(9)),
                    others: vec![],
                },
            }]
        );

        let mut doc = Document::new(new_document_song());
        let command = write_cmd(at(1, 1, 1, Fraction::new(1, 2)), 4, &[(1, 0)]);
        let outcome = doc.apply(Author::User, "Write fret 0", &command).unwrap();
        assert_eq!(outcome.created, vec![at(1, 1, 1, Fraction::new(1, 2))]);
        let beats = &doc.song().tracks[0].bars[0].voices[0].beats;
        assert_eq!(
            beats,
            &vec![
                Beat {
                    duration: Duration::plain(2),
                    content: BeatContent::Rest,
                },
                Beat {
                    duration: Duration::plain(4),
                    content: BeatContent::Notes {
                        first: Note::new(1, Fret::Number(0)),
                        others: vec![],
                    },
                },
            ]
        );
    }

    #[test]
    fn writing_inside_a_beat_replaces_overlaps_and_keeps_later_beats() {
        let mut doc = Document::new(sample_song());
        let before = doc.song().tracks[0].bars[0].voices[0].beats.clone();
        let command = write_cmd(at(1, 1, 1, Fraction::new(1, 8)), 4, &[(1, 0)]);
        let outcome = doc.apply(Author::User, "Write fret 0", &command).unwrap();
        let beats = &doc.song().tracks[0].bars[0].voices[0].beats;
        assert_eq!(beats.len(), 7);
        assert_eq!(
            beats
                .iter()
                .map(|beat| beat.duration.length())
                .collect::<Vec<_>>(),
            vec![
                Fraction::new(1, 8),
                Fraction::new(1, 4),
                Fraction::new(1, 8),
                Fraction::new(1, 8),
                Fraction::new(1, 8),
                Fraction::new(1, 8),
                Fraction::new(1, 8),
            ]
        );
        let replaced: Vec<(Fraction, Beat)> = outcome
            .replaced
            .iter()
            .map(|replaced| match replaced {
                Replaced::Beat { at, beat } => (at.pos, beat.clone()),
                Replaced::Note { .. } => panic!("expected replaced beats"),
            })
            .collect();
        assert_eq!(replaced.len(), 2);
        assert_eq!(replaced[0], (Fraction::new(1, 8), before[1].clone()));
        assert_eq!(replaced[1], (Fraction::new(1, 4), before[2].clone()));
        assert_eq!(&beats[2..], &before[3..]);
        assert_eq!(
            beats[1].content,
            BeatContent::Notes {
                first: Note::new(1, Fret::Number(0)),
                others: vec![],
            }
        );
    }

    #[test]
    fn writing_inside_a_beat_fills_a_sixteenth_gap_rest() {
        let mut doc = Document::new(sample_song());
        let sample = sample_song();
        let before = sample.tracks[0].bars[0].voices[0].beats.clone();
        let command = write_cmd(at(1, 1, 1, Fraction::new(3, 16)), 16, &[(1, 0)]);
        let outcome = doc.apply(Author::User, "Write fret 0", &command).unwrap();
        let voice = &doc.song().tracks[0].bars[0].voices[0];
        assert_eq!(voice.beats.len(), 9);
        assert_eq!(voice.length(), Fraction::new(1, 1));
        assert_eq!(voice.beats[0], before[0]);
        assert_eq!(
            voice.beats[1],
            Beat {
                duration: Duration::plain(16),
                content: BeatContent::Rest,
            }
        );
        assert_eq!(
            voice.beats[2],
            Beat {
                duration: Duration::plain(16),
                content: BeatContent::Notes {
                    first: Note::new(1, Fret::Number(0)),
                    others: vec![],
                },
            }
        );
        assert_eq!(&voice.beats[3..], &before[2..]);
        let replaced: Vec<(Fraction, Beat)> = outcome
            .replaced
            .iter()
            .map(|replaced| match replaced {
                Replaced::Beat { at, beat } => (at.pos, beat.clone()),
                Replaced::Note { .. } => panic!("expected replaced beats"),
            })
            .collect();
        assert_eq!(replaced, vec![(Fraction::new(1, 8), before[1].clone())]);
    }

    #[test]
    fn set_duration_shortening_leaves_a_gap_rest_and_drops_target_replacement() {
        let mut doc = Document::new(sample_song());
        let sample = sample_song();
        let before = sample.tracks[0].bars[1].voices[0].beats.clone();
        let command = Command::SetDuration(SetDuration {
            at: at(1, 2, 1, Fraction::ZERO),
            value: NoteValue::plain(4),
        });
        let outcome = doc.apply(Author::User, "Set duration", &command).unwrap();
        let voice = &doc.song().tracks[0].bars[1].voices[0];
        assert_eq!(
            voice
                .beats
                .iter()
                .map(|beat| beat.duration)
                .collect::<Vec<_>>(),
            vec![
                Duration::plain(4),
                Duration::plain(4),
                Duration::plain(8),
                Duration::plain(8),
                Duration::plain(4),
            ]
        );
        assert_eq!(voice.beats[0].content, before[0].content);
        assert_eq!(voice.beats[1].content, BeatContent::Rest);
        assert_eq!(&voice.beats[2..], &before[1..]);
        assert_eq!(voice.length(), Fraction::new(1, 1));
        assert_eq!(outcome.created, vec![at(1, 2, 1, Fraction::ZERO)]);
        assert!(outcome.replaced.is_empty());
    }

    #[test]
    fn set_duration_across_a_barline_ties_the_remainder() {
        let mut doc = Document::new(sample_song());
        let sample = sample_song();
        let command = Command::SetDuration(SetDuration {
            at: at(1, 6, 1, Fraction::new(3, 4)),
            value: NoteValue::plain(2),
        });
        let outcome = doc.apply(Author::User, "Set duration", &command).unwrap();
        assert_eq!(
            outcome.created,
            vec![
                at(1, 6, 1, Fraction::new(3, 4)),
                at(1, 7, 1, Fraction::ZERO),
            ]
        );
        assert_eq!(
            outcome.touched,
            Touched::Bars(vec![BarRef { track: 0, bar: 6 }])
        );
        assert_eq!(doc.song().tracks[0].bars[5], sample.tracks[0].bars[5]);
        let bar7 = &doc.song().tracks[0].bars[6].voices[0];
        assert_eq!(bar7.beats.len(), 7);
        assert_eq!(
            bar7.beats[0],
            Beat {
                duration: Duration::plain(4),
                content: BeatContent::Notes {
                    first: Note {
                        string: 2,
                        fret: Fret::Number(8),
                        tied: true,
                    },
                    others: vec![],
                },
            }
        );
        assert_eq!(
            &bar7.beats[1..],
            &sample.tracks[0].bars[6].voices[0].beats[2..]
        );
        let replaced: Vec<(BeatPosition, Beat)> = outcome
            .replaced
            .iter()
            .map(|replaced| match replaced {
                Replaced::Beat { at, beat } => (*at, beat.clone()),
                Replaced::Note { .. } => panic!("expected replaced beats"),
            })
            .collect();
        assert_eq!(
            replaced,
            vec![
                (
                    at(1, 7, 1, Fraction::ZERO),
                    sample.tracks[0].bars[6].voices[0].beats[0].clone()
                ),
                (
                    at(1, 7, 1, Fraction::new(1, 8)),
                    sample.tracks[0].bars[6].voices[0].beats[1].clone()
                ),
            ]
        );
    }

    #[test]
    fn write_beat_errors_leave_the_document_unchanged() {
        let sample = sample_song();
        let mut doc = Document::new(sample.clone());
        let command = write_cmd(at(1, 8, 1, Fraction::new(1, 2)), 1, &[(1, 0)]);
        let error = doc.apply(Author::User, "Write", &command).unwrap_err();
        assert_eq!(error, CommandError::NoNextBar { bar: 8 });
        assert_eq!(doc.revision(), 0);
        assert_eq!(doc.song(), &sample);
        assert!(doc.history().is_empty());

        assert_eq!(
            error_of(write_cmd(at(1, 1, 1, Fraction::new(1, 1)), 4, &[(1, 0)])),
            CommandError::PosOutsideBar {
                bar: 1,
                pos: Fraction::new(1, 1),
                length: Fraction::new(1, 1),
            }
        );
        assert_eq!(
            error_of(write_cmd(at(1, 9, 1, Fraction::ZERO), 4, &[(1, 0)])),
            CommandError::NoBar { bar: 9, bars: 8 }
        );
        assert_eq!(
            error_of(write_cmd(at(1, 1, 1, Fraction::new(5, 4)), 4, &[(7, 0)])),
            CommandError::PosOutsideBar {
                bar: 1,
                pos: Fraction::new(5, 4),
                length: Fraction::new(1, 1),
            }
        );
        assert_eq!(
            error_of(Command::WriteBeat(WriteBeat {
                at: at(1, 1, 1, Fraction::new(5, 4)),
                value: NoteValue {
                    length: Fraction::new(3, 8),
                    dots: 0,
                    tuplet: None,
                },
                notes: vec![NoteInput { string: 1, fret: 0 }],
            })),
            CommandError::PosOutsideBar {
                bar: 1,
                pos: Fraction::new(5, 4),
                length: Fraction::new(1, 1),
            }
        );
        assert_eq!(
            error_of(write_cmd(at(1, 1, 1, Fraction::ZERO), 4, &[(1, 0), (1, 3)])),
            CommandError::DuplicateString { string: 1 }
        );
        assert_eq!(
            error_of(write_cmd(at(1, 1, 1, Fraction::ZERO), 4, &[(7, 0)])),
            CommandError::InvalidString { string: 7 }
        );
        assert_eq!(
            error_of(write_cmd(at(1, 1, 1, Fraction::ZERO), 4, &[(1, 25)])),
            CommandError::InvalidFret { fret: 25 }
        );
        assert_eq!(
            error_of(Command::WriteBeat(WriteBeat {
                at: at(1, 1, 1, Fraction::ZERO),
                value: NoteValue {
                    length: Fraction::new(3, 8),
                    dots: 0,
                    tuplet: None,
                },
                notes: vec![NoteInput { string: 1, fret: 0 }],
            })),
            CommandError::InvalidLength {
                length: Fraction::new(3, 8)
            }
        );
        assert_eq!(
            error_of(Command::WriteBeat(WriteBeat {
                at: at(1, 1, 1, Fraction::ZERO),
                value: NoteValue {
                    length: Fraction::new(1, 4),
                    dots: 4,
                    tuplet: None,
                },
                notes: vec![NoteInput { string: 1, fret: 0 }],
            })),
            CommandError::InvalidDots { dots: 4 }
        );
        assert_eq!(
            error_of(Command::WriteBeat(WriteBeat {
                at: at(1, 1, 1, Fraction::ZERO),
                value: NoteValue {
                    length: Fraction::new(1, 4),
                    dots: 0,
                    tuplet: Some(crate::Tuplet { n: 0, m: 2 }),
                },
                notes: vec![NoteInput { string: 1, fret: 0 }],
            })),
            CommandError::InvalidTuplet { n: 0, m: 2 }
        );
        assert_eq!(
            error_of(Command::WriteBeat(WriteBeat {
                at: at(1, 1, 1, Fraction::ZERO),
                value: NoteValue {
                    length: Fraction::new(1, 1),
                    dots: 0,
                    tuplet: Some(crate::Tuplet { n: 1, m: 32 }),
                },
                notes: vec![NoteInput { string: 1, fret: 0 }],
            })),
            CommandError::NoNextBar { bar: 8 }
        );
    }

    #[test]
    fn no_beat_at_display_and_code_match_mcp() {
        let mut song = sample_song();
        let error = execute(
            &mut song,
            &Command::DeleteBeat(DeleteBeat {
                at: at(1, 2, 1, Fraction::new(3, 8)),
            }),
        )
        .unwrap_err();
        assert_eq!(error.code(), "no_beat_at");
        assert_eq!(
            error.to_string(),
            "No beat at bar 2 pos 3/8 voice 1. Beats there: 0, 1/2, 5/8, 3/4."
        );
    }

    #[test]
    fn set_note_delete_note_and_delete_rest_beat() {
        let mut doc = Document::new(new_document_song());
        doc.apply(
            Author::User,
            "Rest",
            &Command::WriteBeat(WriteBeat {
                at: at(1, 1, 1, Fraction::ZERO),
                value: NoteValue::plain(4),
                notes: vec![],
            }),
        )
        .unwrap();
        let note_pos = note_at(at(1, 1, 1, Fraction::ZERO), 2);
        let outcome = doc
            .apply(
                Author::User,
                "Set note",
                &Command::SetNote(SetNote {
                    at: note_pos,
                    fret: 3,
                }),
            )
            .unwrap();
        assert!(outcome.changed);
        assert!(outcome.replaced.is_empty());
        assert_eq!(
            doc.song().tracks[0].bars[0].voices[0].beats[0].content,
            BeatContent::Notes {
                first: Note::new(2, Fret::Number(3)),
                others: vec![],
            }
        );
        let outcome = doc
            .apply(
                Author::User,
                "Set note",
                &Command::SetNote(SetNote {
                    at: note_pos,
                    fret: 5,
                }),
            )
            .unwrap();
        assert_eq!(
            outcome.replaced,
            vec![Replaced::Note {
                at: note_pos,
                note: Note::new(2, Fret::Number(3)),
            }]
        );
        assert_eq!(
            doc.song().tracks[0].bars[0].voices[0].beats[0].content,
            BeatContent::Notes {
                first: Note::new(2, Fret::Number(5)),
                others: vec![],
            }
        );
        let outcome = doc
            .apply(
                Author::User,
                "Delete note",
                &Command::DeleteNote(DeleteNote { at: note_pos }),
            )
            .unwrap();
        assert!(outcome.changed);
        let beat = &doc.song().tracks[0].bars[0].voices[0].beats[0];
        assert_eq!(beat.duration, Duration::plain(4));
        assert_eq!(beat.content, BeatContent::Rest);

        let revision = doc.revision();
        let history = doc.history().len();
        let outcome = doc
            .apply(
                Author::User,
                "Delete beat",
                &Command::DeleteBeat(DeleteBeat {
                    at: at(1, 1, 1, Fraction::ZERO),
                }),
            )
            .unwrap();
        assert!(!outcome.changed);
        assert_eq!(outcome.revision, revision);
        assert_eq!(outcome.touched, Touched::Bars(vec![]));
        assert_eq!(doc.revision(), revision);
        assert_eq!(doc.history().len(), history);
    }

    #[test]
    fn ties_need_the_same_fret_before_and_cross_barlines() {
        let mut doc = Document::new(new_document_song());
        for pos in [Fraction::ZERO, Fraction::new(1, 4)] {
            doc.apply(
                Author::User,
                "Write fret 9",
                &write_cmd(at(1, 1, 1, pos), 4, &[(3, 9)]),
            )
            .unwrap();
        }
        let tie_pos = note_at(at(1, 1, 1, Fraction::new(1, 4)), 3);
        let outcome = doc
            .apply(
                Author::User,
                "Tie",
                &Command::SetTie(SetTie {
                    at: tie_pos,
                    tied: true,
                }),
            )
            .unwrap();
        assert!(outcome.changed);
        let beats = &doc.song().tracks[0].bars[0].voices[0].beats;
        assert!(!beats[0].content.notes().next().unwrap().tied);
        assert!(beats[1].content.notes().next().unwrap().tied);
        let outcome = doc
            .apply(
                Author::User,
                "Untie",
                &Command::SetTie(SetTie {
                    at: tie_pos,
                    tied: false,
                }),
            )
            .unwrap();
        assert!(outcome.changed);
        assert!(
            !doc.song().tracks[0].bars[0].voices[0].beats[1]
                .content
                .notes()
                .next()
                .unwrap()
                .tied
        );

        let mut doc = Document::new(sample_song());
        let error = doc
            .apply(
                Author::User,
                "Tie",
                &Command::SetTie(SetTie {
                    at: note_at(at(1, 1, 1, Fraction::new(1, 4)), 4),
                    tied: true,
                }),
            )
            .unwrap_err();
        assert_eq!(
            error,
            CommandError::NoTieSource {
                bar: 1,
                pos: Fraction::new(1, 4),
                voice: 1,
                string: 4,
                fret: "10".into(),
            }
        );

        let mut doc = Document::new(sample_song());
        doc.apply(
            Author::User,
            "Set duration",
            &Command::SetDuration(SetDuration {
                at: at(1, 6, 1, Fraction::new(3, 4)),
                value: NoteValue::plain(2),
            }),
        )
        .unwrap();
        assert_eq!(
            tie_source(
                &doc.song().tracks[0].bars,
                Address {
                    track: 0,
                    bar: 6,
                    voice: 0,
                    beat: 0,
                    string: Some(2),
                },
            ),
            Some(Address {
                track: 0,
                bar: 5,
                voice: 0,
                beat: 2,
                string: Some(2),
            })
        );
        let barline_tie = note_at(at(1, 7, 1, Fraction::ZERO), 2);
        let outcome = doc
            .apply(
                Author::User,
                "Untie",
                &Command::SetTie(SetTie {
                    at: barline_tie,
                    tied: false,
                }),
            )
            .unwrap();
        assert!(outcome.changed);
        let outcome = doc
            .apply(
                Author::User,
                "Tie",
                &Command::SetTie(SetTie {
                    at: barline_tie,
                    tied: true,
                }),
            )
            .unwrap();
        assert!(outcome.changed);
        assert!(
            doc.song().tracks[0].bars[6].voices[0].beats[0]
                .content
                .notes()
                .next()
                .unwrap()
                .tied
        );
    }

    #[test]
    fn insert_delete_and_clear_bars_touch_all_or_listed_bars() {
        let sample = sample_song();
        let mut doc = Document::new(sample.clone());
        let outcome = doc
            .apply(
                Author::User,
                "Insert bars",
                &Command::InsertBars(InsertBars { bar: 3, count: 2 }),
            )
            .unwrap();
        assert_eq!(outcome.touched, Touched::AllBars);
        assert_eq!(outcome.revision, 1);
        let track = &doc.song().tracks[0];
        assert_eq!(track.bars.len(), 10);
        for index in [2, 3] {
            assert_eq!(doc.song().bars[index].meter, TimeSignature::COMMON);
            assert_eq!(track.bars[index].voices.len(), 1);
            assert!(track.bars[index].voices[0].beats.is_empty());
        }
        assert_eq!(track.bars[4], sample.tracks[0].bars[2]);
        assert_eq!(&track.bars[5..], &sample.tracks[0].bars[3..]);

        let mut doc = Document::new(sample.clone());
        doc.apply(
            Author::User,
            "Append bars",
            &Command::InsertBars(InsertBars { bar: 9, count: 2 }),
        )
        .unwrap();
        assert_eq!(doc.song().tracks[0].bars.len(), 10);
        assert_eq!(doc.song().tracks[0].bars[..8], sample.tracks[0].bars[..]);
        for index in [8, 9] {
            assert_eq!(
                doc.song().tracks[0].bars[index],
                crate::Bar {
                    voices: vec![Voice { beats: vec![] }],
                }
            );
        }

        let mut doc = Document::new(sample.clone());
        let error = doc
            .apply(
                Author::User,
                "Insert bars",
                &Command::InsertBars(InsertBars { bar: 10, count: 1 }),
            )
            .unwrap_err();
        assert_eq!(
            error,
            CommandError::InvalidBarRange {
                first: 10,
                last: 10,
                bars: 8,
            }
        );
        let error = doc
            .apply(
                Author::User,
                "Delete bars",
                &Command::DeleteBars(DeleteBars { bar: 1, count: 8 }),
            )
            .unwrap_err();
        assert_eq!(error, CommandError::CannotDeleteAllBars);
        assert_eq!(doc.revision(), 0);
        assert_eq!(doc.song(), &sample);

        let outcome = doc
            .apply(
                Author::User,
                "Clear range",
                &Command::ClearRange(ClearRange {
                    track: 1,
                    voice: 1,
                    first_bar: 2,
                    last_bar: 3,
                }),
            )
            .unwrap();
        assert_eq!(
            outcome.touched,
            Touched::Bars(vec![
                BarRef { track: 0, bar: 1 },
                BarRef { track: 0, bar: 2 },
            ])
        );
        assert!(doc.song().tracks[0].bars[1].voices[0].beats.is_empty());
        assert!(doc.song().tracks[0].bars[2].voices[0].beats.is_empty());
        assert_eq!(doc.song().tracks[0].bars[0], sample.tracks[0].bars[0]);
        assert_eq!(doc.song().tracks[0].bars[3], sample.tracks[0].bars[3]);
    }

    #[test]
    fn insert_bars_rejects_ranges_past_the_bar_limit() {
        let sample = sample_song();
        let mut doc = Document::new(sample.clone());
        let error = doc
            .apply(
                Author::User,
                "Insert bars",
                &Command::InsertBars(InsertBars {
                    bar: 1,
                    count: u32::MAX,
                }),
            )
            .unwrap_err();
        assert_eq!(
            error,
            CommandError::InvalidBarRange {
                first: 1,
                last: u32::MAX - 1,
                bars: 8,
            }
        );
        assert_eq!(doc.song(), &sample);
        assert_eq!(doc.revision(), 0);

        let mut doc = Document::new(sample.clone());
        let error = doc
            .apply(
                Author::User,
                "Insert bars",
                &Command::InsertBars(InsertBars {
                    bar: 1,
                    count: MAX_BARS,
                }),
            )
            .unwrap_err();
        assert_eq!(
            error,
            CommandError::InvalidBarRange {
                first: 1,
                last: MAX_BARS,
                bars: 8,
            }
        );
        assert_eq!(doc.song(), &sample);
        assert_eq!(doc.revision(), 0);

        let mut doc = Document::new(sample.clone());
        let error = doc
            .apply(
                Author::User,
                "Insert bars",
                &Command::InsertBars(InsertBars {
                    bar: 9,
                    count: MAX_BARS - 7,
                }),
            )
            .unwrap_err();
        assert_eq!(
            error,
            CommandError::InvalidBarRange {
                first: 9,
                last: MAX_BARS + 1,
                bars: 8,
            }
        );
        assert_eq!(doc.song(), &sample);

        let mut doc = Document::new(sample);
        doc.apply(
            Author::User,
            "Insert bars",
            &Command::InsertBars(InsertBars {
                bar: 9,
                count: MAX_BARS - 8,
            }),
        )
        .unwrap();
        assert_eq!(doc.song().tracks[0].bars.len(), MAX_BARS as usize);
    }

    #[test]
    fn a_pos_off_the_time_grid_is_rejected_before_any_arithmetic() {
        let pos = Fraction::new(1, i64::MAX);
        let write = write_cmd(at(1, 1, 1, pos), 4, &[(1, 0)]);
        assert_eq!(error_of(write).code(), "invalid_pos");
        let set = Command::SetDuration(SetDuration {
            at: at(1, 1, 1, pos),
            value: NoteValue::plain(4),
        });
        assert_eq!(error_of(set).code(), "invalid_pos");
    }

    #[test]
    fn unrelated_tuplets_add_up_in_one_bar() {
        let mut song = new_document_song();
        let mut pos = Fraction::ZERO;
        for n in [31, 29, 23, 19, 17, 13] {
            let value = NoteValue {
                length: Fraction::new(1, 128),
                dots: 3,
                tuplet: Some(crate::Tuplet { n, m: 1 }),
            };
            let command = Command::WriteBeat(WriteBeat {
                at: at(1, 1, 1, pos),
                value,
                notes: Vec::new(),
            });
            execute(&mut song, &command).unwrap();
            pos = pos + value.duration().unwrap().length();
        }
        assert_eq!(song.tracks[0].bars[0].voices[0].length(), pos);
    }
}
