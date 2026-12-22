//! Running one editing command on a song.

mod bars;
mod beats;
mod course;
#[cfg(test)]
mod gesture_tests;
mod mark;
#[cfg(test)]
mod mark_tests;
mod notes;
mod passage;
mod place;
mod range;
mod refinger;
mod settings;
mod sound_range;
#[cfg(test)]
mod sound_range_tests;
#[cfg(test)]
mod staff_sign_tests;
mod technique;
#[cfg(test)]
mod technique_tests;
#[cfg(test)]
mod tests;
mod time;
#[cfg(test)]
mod time_tests;
#[cfg(test)]
mod track_tests;
mod tracks;

use serde::ser::SerializeMap;

use crate::{
    Bar, Beat, BeatPosition, Command, CommandError, Fraction, Fret, MAX_FRET, MAX_VOICES,
    MasterBar, Note, NoteInput, NotePosition, STRING_COUNT, Song, Voice,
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
    /// The number an added or moved track now has.
    pub track: Option<u32>,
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
                map.serialize_entry("was", &format!("fret {}", note.fret))?;
            }
        }
        map.end()
    }
}

/// Run `command` on `song`. On error `song` may be partly changed: run it on a working copy
/// (Document does).
pub fn execute(song: &mut Song, command: &Command) -> Result<Applied, CommandError> {
    match command {
        Command::WriteBeat(command) => beats::execute_write_beat(song, command),
        Command::SetNote(command) => notes::execute_set_note(song, command),
        Command::DeleteNote(command) => notes::execute_delete_note(song, command),
        Command::SetDuration(command) => beats::execute_set_duration(song, command),
        Command::DeleteBeat(command) => beats::execute_delete_beat(song, command),
        Command::SetTie(command) => notes::execute_set_tie(song, command),
        Command::InsertBars(command) => bars::execute_insert_bars(song, command),
        Command::DeleteBars(command) => bars::execute_delete_bars(song, command),
        Command::ClearRange(command) => bars::execute_clear_range(song, command),
        Command::SetSongInfo(command) => settings::set_song_info(song, command),
        Command::SetTempo(command) => settings::set_tempo(song, command),
        Command::SetKey(command) => settings::set_key(song, command),
        Command::SetTimeSignature(command) => settings::set_time_signature(song, command),
        Command::SetSection(command) => settings::set_section(song, command),
        Command::SetTrack(command) => settings::set_track(song, command),
        Command::MakeTuplet(command) => time::execute_make_tuplet(song, command),
        Command::RemoveTuplet(command) => time::execute_remove_tuplet(song, command),
        Command::InsertTime(command) => time::execute_insert_time(song, command),
        Command::DeleteTime(command) => time::execute_delete_time(song, command),
        Command::SetTechnique(command) => technique::execute_set_technique(song, command),
        Command::ClearTechnique(command) => technique::execute_clear_technique(song, command),
        Command::SetMark(command) => mark::execute_set_mark(song, command),
        Command::ClearMark(command) => mark::execute_clear_mark(song, command),
        Command::SetRepeat(command) => mark::execute_set_repeat(song, command),
        Command::SetEnding(command) => mark::execute_set_ending(song, command),
        Command::SetSwing(command) => settings::set_swing(song, command),
        Command::SetSign(command) => course::execute_set_sign(song, command),
        Command::ClearSign(command) => course::execute_clear_sign(song, command),
        Command::AddTrack(command) => tracks::add_track(song, command),
        Command::DeleteTrack(command) => tracks::delete_track(song, command),
        Command::DuplicateTrack(command) => tracks::duplicate_track(song, command),
        Command::MoveTrack(command) => tracks::move_track(song, command),
        Command::SetVoicesEnabled(command) => tracks::set_voices_enabled(song, command),
    }
}

pub(super) fn track_index(song: &Song, track: u32) -> Result<usize, CommandError> {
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

/// The index of bar `bar`; every track has the same bars.
pub(super) fn bar_index(song: &Song, bar: u32) -> Result<usize, CommandError> {
    let bars = song.bars.len();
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

pub(super) fn voice_index(voice: u32) -> Result<usize, CommandError> {
    if !(1..=MAX_VOICES).contains(&voice) {
        return Err(CommandError::NoVoice { voice });
    }
    Ok(usize::try_from(voice - 1).expect("voice index fits usize"))
}

pub(super) fn resolve_bar_voice(
    song: &Song,
    at: BeatPosition,
) -> Result<(usize, usize, usize), CommandError> {
    let track = track_index(song, at.track)?;
    let bar = bar_index(song, at.bar)?;
    let voice = voice_index(at.voice)?;
    if voice > 0 && !song.voices_enabled {
        return Err(CommandError::VoicesDisabled { voice: at.voice });
    }
    Ok((track, bar, voice))
}

pub(super) fn validate_string(string: u8) -> Result<(), CommandError> {
    if (1..=STRING_COUNT).contains(&string) {
        Ok(())
    } else {
        Err(CommandError::InvalidString { string })
    }
}

pub(super) fn validate_fret(fret: Fret) -> Result<(), CommandError> {
    match fret {
        Fret::Number(fret) if fret > MAX_FRET => Err(CommandError::InvalidFret { fret }),
        _ => Ok(()),
    }
}

pub(super) fn validate_notes(notes: &[NoteInput]) -> Result<(), CommandError> {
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

pub(super) fn validate_pos(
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

pub(super) fn no_beat_at(at: BeatPosition, bar: &Bar, voice: usize) -> CommandError {
    let starts = bar.voices.get(voice).map_or_else(Vec::new, Voice::starts);
    CommandError::NoBeatAt {
        bar: at.bar,
        pos: at.pos,
        voice: at.voice,
        starts,
    }
}

pub(super) fn find_beat(bar: &Bar, voice: usize, pos: Fraction) -> Option<usize> {
    bar.voices.get(voice)?.beat_at(pos)
}
