//! What the window frame says about the cursor: where it is, the note under it and the note
//! value in force there.

use crate::{
    Accidental, Beat, BeatContent, Cursor, Fraction, Fret, Note, NoteValue, Song, TimeSignature,
    TrackSound, Tuning, Tuplet, WrittenPitch, next_note, pitch_name,
};

mod mark_names;

use mark_names::mark_names;

/// Ticks of a quarter note in the transport counter.
const TICKS_PER_QUARTER: i128 = 960;

/// The cursor's place and what is there, ready to print. Bar and beat count from 1.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CursorReadout {
    pub bar: usize,
    /// The beat of the time signature that the cursor is in.
    pub beat: i128,
    pub tick: i128,
    pub string: u8,
    /// The note on the cursor's string.
    pub note: Option<Note>,
    /// Sounding pitch of that note, spelled in the song's key, e.g. "A4".
    pub pitch: Option<String>,
    /// The beat under the cursor is a rest.
    pub rest: bool,
    /// The value of the beat under the cursor, or of the next new beat at the append point.
    /// None for a length no note value writes.
    pub value: Option<NoteValue>,
    /// There is a beat under the cursor (not the append point).
    pub on_beat: bool,
    /// The techniques of the note and its beat, in words.
    pub marks: Vec<String>,
    /// The cursor's voice, from 1; None while the song has one voice.
    pub voice: Option<usize>,
}

/// Read the cursor in `song`. `next_value` is the value a new beat would get.
pub fn cursor_readout(song: &Song, cursor: Cursor, next_value: NoteValue) -> CursorReadout {
    let track = song.tracks.get(cursor.track);
    let bar = track.and_then(|track| track.bars.get(cursor.bar));
    let beat: Option<&Beat> = bar
        .and_then(|bar| bar.voices.get(cursor.voice))
        .and_then(|voice| voice.beats.get(voice.beat_at(cursor.pos)?));
    let master = song.bars.get(cursor.bar);
    let denominator = master.map_or(4, |master| i128::from(master.meter.denominator));
    let beats_in = cursor.pos.numer() * denominator / cursor.pos.denom();
    let past_beat = cursor.pos - Fraction::new(beats_in as i64, denominator as i64);
    let tick = past_beat.numer() * 4 * TICKS_PER_QUARTER / past_beat.denom();
    let note = beat.and_then(|beat| {
        beat.content
            .notes()
            .find(|note| note.string == cursor.string)
    });
    let pitch = note
        .zip(track)
        .and_then(|(note, track)| track.sounding_tuning().sounding_midi(note))
        .zip(master)
        .map(|(midi, master)| sounding_name(master.key.spell(midi)));

    let next_fret = note.zip(track).and_then(|(note, track)| {
        let index = bar?.voices.get(cursor.voice)?.beat_at(cursor.pos)?;
        let (bar, beat) = next_note(&track.bars, cursor.bar, cursor.voice, index, note.string)?;
        let beat = &track.bars[bar].voices[cursor.voice].beats[beat];
        beat.content
            .notes()
            .find(|next| next.string == note.string)
            .map(|next| next.fret)
    });
    let marks = beat.map_or_else(Vec::new, |beat| mark_names(note, beat, next_fret));

    CursorReadout {
        bar: cursor.bar + 1,
        beat: beats_in + 1,
        tick,
        string: cursor.string,
        note,
        pitch,
        rest: beat.is_some_and(|beat| beat.content == BeatContent::Rest),
        value: beat.map_or(Some(next_value), |beat| {
            NoteValue::of_duration(beat.duration)
        }),
        on_beat: beat.is_some(),
        marks,
        voice: song.voices_enabled.then_some(cursor.voice + 1),
    }
}

/// The counter at `pos` whole notes into bar `bar` (from 0) in `meter`, for a place between
/// written ones.
pub fn counter_at(bar: usize, pos: f64, meter: TimeSignature) -> String {
    // A hair under a tick is the tick itself.
    let ticks = (pos.max(0.0) * (4 * TICKS_PER_QUARTER) as f64 + 1e-3) as i128;
    let per_beat = 4 * TICKS_PER_QUARTER / i128::from(meter.denominator);
    counter(bar + 1, ticks / per_beat + 1, ticks % per_beat)
}

fn counter(bar: usize, beat: i128, tick: i128) -> String {
    format!("{bar:03}.{beat:02}.{tick:03}")
}

/// "E minor · 4/4 · Standard tuning": the key and meter at the cursor and the track's tuning.
pub fn song_summary(song: &Song, cursor: Cursor) -> String {
    let bar = song.bars.get(cursor.bar).map(|bar| {
        let meter = bar.meter;
        format!(
            "{} · {}/{}",
            bar.key.label(),
            meter.numerator,
            meter.denominator
        )
    });
    let track = song.tracks.get(cursor.track);
    let tuning = track.map(|track| tuning_name(track.tuning));
    let capo = track
        .filter(|track| track.capo > 0)
        .map(|track| format!("Capo {}", track.capo));
    // Only for a track that changes its sound: elsewhere Song Settings says it.
    let sound = track.and_then(|track| {
        let sounds = track.sounds();
        sounds
            .changes()
            .then(|| match sounds.at(cursor.bar, cursor.pos) {
                TrackSound::Clean => "Clean sound".to_string(),
                TrackSound::Distorted => "Distorted sound".to_string(),
            })
    });
    let parts: Vec<String> = [bar, tuning, capo, sound].into_iter().flatten().collect();
    parts.join(" · ")
}

/// "Drop D tuning", or the open strings from the lowest up.
pub fn tuning_name(tuning: Tuning) -> String {
    if let Some(preset) = tuning.preset() {
        return format!("{} tuning", preset.label);
    }
    let strings: Vec<String> = tuning
        .open_midi
        .iter()
        .rev()
        .map(|&midi| pitch_name(midi))
        .collect();
    strings.join(" ")
}

impl CursorReadout {
    /// "bar 6 · beat 2 · string 2 · fret 10", with " · voice 1" while voices are on.
    pub fn position_text(&self) -> String {
        let mut place = format!(
            "bar {} · beat {} · string {}",
            self.bar, self.beat, self.string
        );
        if let Some(note) = self.note {
            place.push_str(&format!(" · fret {}", note.fret));
        }
        if let Some(voice) = self.voice {
            place.push_str(&format!(" · voice {voice}"));
        }
        place
    }

    /// The transport counter, "006.02.000": bar, beat and ticks.
    pub fn counter_text(&self) -> String {
        counter(self.bar, self.beat, self.tick)
    }

    /// The pitch or kind of thing under the cursor: "A4", "Dead note", "Rest" or "No note".
    pub fn note_name(&self) -> &str {
        match (&self.pitch, self.note) {
            (Some(pitch), _) => pitch,
            (None, Some(_)) => "Dead note",
            (None, None) if self.rest => "Rest",
            (None, None) => "No note",
        }
    }

    /// What follows the name: ", string 2, fret 10".
    pub fn note_place(&self) -> String {
        match self.note {
            Some(Note {
                fret: Fret::Number(fret),
                ..
            }) => format!(", string {}, fret {fret}", self.string),
            Some(_) => format!(", string {}", self.string),
            None => format!(" on string {}", self.string),
        }
    }

    /// "Half note", "Dotted eighth note", "Eighth note triplet".
    pub fn value_text(&self) -> String {
        let Some(value) = self.value else {
            return "Irregular length".to_string();
        };
        let dots = match value.dots {
            0 => "",
            1 => "dotted ",
            2 => "double-dotted ",
            _ => "triple-dotted ",
        };
        let name = match value.length.denom() {
            1 => "whole",
            2 => "half",
            4 => "quarter",
            8 => "eighth",
            16 => "16th",
            32 => "32nd",
            64 => "64th",
            _ => "128th",
        };
        let tuplet = if value.tuplet.is_empty() {
            String::new()
        } else if value.tuplet == Tuplet::TRIPLET.into() {
            " triplet".to_string()
        } else {
            format!(" in {}", value.tuplet)
        };
        let mut text = format!("{dots}{name} note{tuplet}");
        if let Some(first) = text.get_mut(0..1) {
            first.make_ascii_uppercase();
        }
        text
    }

    /// The card's second line: "Half note · bend and release".
    pub fn detail_text(&self) -> String {
        if self.marks.is_empty() {
            return self.value_text();
        }
        format!("{} · {}", self.value_text(), self.marks.join(", "))
    }

    /// The note-length key in force: 1 (whole) to 8 (128th).
    pub fn length_key(&self) -> Option<u8> {
        let denom = self.value?.length.denom();
        u8::try_from(denom.trailing_zeros() + 1).ok()
    }

    pub fn dotted(&self) -> bool {
        self.on_beat && self.value.is_some_and(|value| value.dots > 0)
    }

    pub fn in_tuplet(&self) -> bool {
        self.on_beat && self.value.is_some_and(|value| !value.tuplet.is_empty())
    }

    pub fn tied(&self) -> bool {
        self.note.is_some_and(|note| note.tied)
    }

    /// Halving still gives a note value.
    pub fn can_halve(&self) -> bool {
        self.length_key().is_some_and(|key| key < 8)
    }

    /// Doubling still gives a note value.
    pub fn can_double(&self) -> bool {
        self.length_key().is_some_and(|key| key > 1)
    }
}

/// Guitar notation is written an octave above what sounds; this names what sounds.
pub(crate) fn sounding_name(written: WrittenPitch) -> String {
    let sign = match written.alteration {
        Accidental::DoubleFlat => "𝄫",
        Accidental::Flat => "♭",
        Accidental::Natural => "",
        Accidental::Sharp => "♯",
        Accidental::DoubleSharp => "𝄪",
    };
    format!("{:?}{sign}{}", written.letter, written.octave - 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample_song;

    #[test]
    fn the_counter_of_a_place_between_beats_counts_as_the_cursor_does() {
        let eighth = Fraction::new(1, 8);
        assert_eq!(
            counter_at(5, eighth.as_f64(), TimeSignature::COMMON),
            read(5, eighth, 2).counter_text()
        );
        let six_eight = TimeSignature::new(6, 8).expect("valid");
        assert_eq!(counter_at(0, 0.3749999999, six_eight), "001.04.000");
    }

    fn read(bar: usize, pos: Fraction, string: u8) -> CursorReadout {
        let cursor = Cursor {
            track: 0,
            bar,
            voice: 0,
            pos,
            string,
        };
        cursor_readout(&sample_song(), cursor, NoteValue::plain(8))
    }

    #[test]
    fn a_fretted_note_reads_its_place_pitch_and_value() {
        let readout = read(5, Fraction::new(1, 4), 2);
        assert_eq!(
            readout.position_text(),
            "bar 6 · beat 2 · string 2 · fret 10"
        );
        assert_eq!(readout.counter_text(), "006.02.000");
        assert_eq!(readout.note_name(), "A4");
        assert_eq!(readout.note_place(), ", string 2, fret 10");
        assert_eq!(readout.value_text(), "Half note");
        assert_eq!(readout.length_key(), Some(2));
        assert!(readout.can_halve() && readout.can_double());
        assert!(!readout.dotted() && !readout.tied() && !readout.rest);
    }

    #[test]
    fn the_second_line_lists_the_techniques_of_the_note() {
        let bent = read(5, Fraction::new(1, 4), 2);
        assert_eq!(bent.detail_text(), "Half note · bend and release");
        let hammered = read(0, Fraction::new(1, 8), 4);
        assert_eq!(hammered.detail_text(), "Eighth note · hammer-on");
        assert_eq!(read(5, Fraction::ZERO, 3).detail_text(), "Quarter note");
    }

    #[test]
    fn an_empty_string_and_an_offbeat_read_without_a_fret() {
        let readout = read(0, Fraction::new(1, 8), 1);
        assert_eq!(readout.position_text(), "bar 1 · beat 1 · string 1");
        assert_eq!(readout.counter_text(), "001.01.480");
        assert_eq!(readout.note_name(), "No note");
        assert_eq!(readout.note_place(), " on string 1");
    }

    #[test]
    fn a_muted_string_is_a_dead_note() {
        let readout = read(4, Fraction::new(3, 8), 5);
        assert_eq!(readout.note_name(), "Dead note");
        assert_eq!(readout.note_place(), ", string 5");
        assert!(readout.position_text().ends_with("fret x"));
    }

    #[test]
    fn the_append_point_takes_the_next_value() {
        let readout = read(3, Fraction::new(3, 4), 1);
        let append = cursor_readout(
            &crate::new_document_song(),
            Cursor::START,
            NoteValue::plain(8),
        );
        assert!(readout.on_beat);
        assert!(!append.on_beat);
        assert_eq!(append.value_text(), "Eighth note");
        assert_eq!(append.length_key(), Some(4));
    }

    #[test]
    fn the_place_names_the_voice_only_while_voices_are_on() {
        let mut song = sample_song();
        let read = |song: &Song| cursor_readout(song, Cursor::START, NoteValue::plain(8));
        assert!(!read(&song).position_text().contains("voice"));
        song.voices_enabled = true;
        assert_eq!(
            read(&song).position_text(),
            "bar 1 · beat 1 · string 1 · voice 1"
        );
    }

    #[test]
    fn the_summary_names_key_meter_and_tuning() {
        let mut song = sample_song();
        assert_eq!(
            song_summary(&song, Cursor::START),
            "E minor · 4/4 · Standard tuning"
        );
        song.tracks[0].tuning.open_midi[5] = 38;
        assert!(song_summary(&song, Cursor::START).ends_with("Drop D tuning"));
    }
}
