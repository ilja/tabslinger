//! The checks a parsed file passes before it becomes a song.

use super::{SongFile, SongFileError, TrackFile, invalid, key_of};
use crate::{
    Duration, Fraction, Fret, MAX_BARS, MAX_CAPO, MAX_FRET, MAX_TEMPO, MAX_TEXT_CHARS, MAX_TRACKS,
    MAX_VOICES, MIN_TEMPO, NoteMarks, STRING_COUNT, SlideOut,
};

pub(super) fn validate_file(file: &SongFile) -> Result<(), SongFileError> {
    check_text("title", &file.title)?;
    check_text("subtitle", &file.subtitle)?;
    check_text("artist", &file.artist)?;
    check_master_bars(file)?;
    if file.tracks.is_empty() {
        return Err(invalid("tracks", "a song needs at least one track"));
    }
    if file.tracks.len() > MAX_TRACKS {
        return Err(invalid(
            "tracks",
            format!("a song has at most {MAX_TRACKS} tracks"),
        ));
    }
    for (track_index, track) in file.tracks.iter().enumerate() {
        check_track(track_index, track, file.bars.len())?;
    }
    check_beats(file)
}

fn check_text(path: impl Into<String>, text: &str) -> Result<(), SongFileError> {
    if text.chars().count() > MAX_TEXT_CHARS {
        return Err(invalid(
            path,
            format!("text is longer than {MAX_TEXT_CHARS} characters"),
        ));
    }
    Ok(())
}

fn check_master_bars(file: &SongFile) -> Result<(), SongFileError> {
    if file.bars.is_empty() || file.bars.len() > MAX_BARS as usize {
        return Err(invalid(
            "bars",
            format!("a song has 1 to {MAX_BARS} bars, not {}", file.bars.len()),
        ));
    }
    for (index, bar) in file.bars.iter().enumerate() {
        if !(MIN_TEMPO..=MAX_TEMPO).contains(&bar.tempo_bpm) {
            return Err(invalid(
                format!("bars[{index}].tempo_bpm"),
                format!("tempo must be {MIN_TEMPO} to {MAX_TEMPO} bpm"),
            ));
        }
        if key_of(&bar.key).is_none() {
            return Err(invalid(
                format!("bars[{index}].key.fifths"),
                format!("fifths {} is outside -7 to 7", bar.key.fifths),
            ));
        }
        if let Some(section) = &bar.section {
            check_text(format!("bars[{index}].section"), section)?;
        }
    }
    Ok(())
}

fn check_track(index: usize, track: &TrackFile, bars: usize) -> Result<(), SongFileError> {
    check_text(format!("tracks[{index}].name"), &track.name)?;
    check_text(format!("tracks[{index}].instrument"), &track.instrument)?;
    if track.capo > MAX_CAPO || !track.tuning.fits_capo(track.capo) {
        return Err(invalid(
            format!("tracks[{index}].capo"),
            format!("a capo is on fret 0 to {MAX_CAPO} and leaves the top fret at G9 or lower"),
        ));
    }
    if track.bars.len() != bars {
        return Err(invalid(
            format!("tracks[{index}].bars"),
            format!("track has {} bars; the song has {bars}", track.bars.len()),
        ));
    }
    for (bar_index, bar) in track.bars.iter().enumerate() {
        if bar.voices.len() > MAX_VOICES as usize {
            return Err(invalid(
                format!("tracks[{index}].bars[{bar_index}].voices"),
                format!("a bar has at most {MAX_VOICES} voices"),
            ));
        }
    }
    Ok(())
}

fn check_marks(path: &str, fret: Fret, marks: NoteMarks) -> Result<(), SongFileError> {
    let path = format!("{path}.marks");
    if !marks.fits(fret) {
        return Err(invalid(
            path,
            "a muted string takes no mark that needs a pitch, and only it takes a pick scrape",
        ));
    }
    if marks.legato && marks.slide_out.is_some_and(SlideOut::needs_next_note) {
        return Err(invalid(
            path,
            "a note cannot both hammer and slide to the next",
        ));
    }
    Ok(())
}

fn check_fret(path: &str, fret: Fret) -> Result<(), SongFileError> {
    match fret {
        Fret::Number(fret) if fret > MAX_FRET => Err(invalid(
            format!("{path}.fret"),
            format!("fret {fret} is out of range; frets are 0 to {MAX_FRET}"),
        )),
        _ => Ok(()),
    }
}

fn check_beats(file: &SongFile) -> Result<(), SongFileError> {
    for (track_index, track) in file.tracks.iter().enumerate() {
        for (bar_index, bar) in track.bars.iter().enumerate() {
            let bar_path = format!("tracks[{track_index}].bars[{bar_index}]");
            for (voice_index, voice) in bar.voices.iter().enumerate() {
                for (beat_index, beat) in voice.beats.iter().enumerate() {
                    let beat_path = format!("{bar_path}.voices[{voice_index}].beats[{beat_index}]");
                    if beat.duration <= Fraction::ZERO {
                        return Err(invalid(
                            format!("{beat_path}.duration"),
                            "duration must be greater than 0",
                        ));
                    }
                    if beat.dots > Duration::MAX_DOTS {
                        return Err(invalid(
                            format!("{beat_path}.dots"),
                            format!("dots must be at most {}", Duration::MAX_DOTS),
                        ));
                    }
                    let duration = Duration {
                        base: beat.duration,
                        dots: beat.dots,
                        tuplets: beat.tuplet,
                    };
                    if !duration.is_writable() {
                        return Err(invalid(
                            format!("{beat_path}.duration"),
                            "duration is not a length the editor can write",
                        ));
                    }
                    for (grace_index, grace) in beat.marks.grace.iter().enumerate() {
                        check_fret(
                            &format!("{beat_path}.marks.grace[{grace_index}]"),
                            grace.fret,
                        )?;
                    }
                    let mut seen = [false; 7];
                    for (note_index, note) in beat.notes.iter().enumerate() {
                        let note_path = format!("{beat_path}.notes[{note_index}]");
                        if !(1..=STRING_COUNT).contains(&note.string) {
                            return Err(invalid(
                                format!("{note_path}.string"),
                                format!(
                                    "string {} is out of range; strings are 1 to {STRING_COUNT}",
                                    note.string
                                ),
                            ));
                        }
                        if seen[usize::from(note.string)] {
                            return Err(invalid(
                                format!("{note_path}.string"),
                                format!("string {} appears twice in one beat", note.string),
                            ));
                        }
                        seen[usize::from(note.string)] = true;
                        check_marks(&note_path, note.fret, note.marks)?;
                        let plain = note.string < NoteMarks::FIRST_WOUND_STRING;
                        if note.marks.pick_scrape.is_some() && plain {
                            return Err(invalid(
                                format!("{note_path}.marks"),
                                "a pick scrape is on string 4, 5 or 6",
                            ));
                        }
                        check_fret(&note_path, note.fret)?;
                    }
                }
            }
        }
    }
    Ok(())
}
