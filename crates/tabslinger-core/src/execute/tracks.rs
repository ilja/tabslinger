//! add_track, delete_track, move_track and set_voices_enabled.

use super::settings::bounded;
use super::{Applied, track_index};
use crate::{
    AddTrack, Bar, CommandError, DeleteTrack, MAX_CAPO, MAX_TRACKS, MoveTrack, SetVoicesEnabled,
    Song, Track,
};

pub(super) fn add_track(song: &mut Song, command: &AddTrack) -> Result<Applied, CommandError> {
    let count = song.tracks.len();
    if count >= MAX_TRACKS {
        return Err(CommandError::TooManyTracks { max: MAX_TRACKS });
    }
    let index = match command.at {
        None => count,
        Some(at) => usize::try_from(at)
            .ok()
            .and_then(|at| at.checked_sub(1))
            .filter(|&index| index <= count)
            .ok_or(CommandError::NoTrack { track: at })?,
    };
    let capo = command.capo;
    if capo > MAX_CAPO {
        return Err(CommandError::InvalidCapo { capo });
    }
    if !command.tuning.fits_capo(capo) {
        return Err(CommandError::TuningTooHigh { capo });
    }
    let track = Track {
        name: bounded("track name", &command.name)?,
        instrument: bounded("instrument", &command.instrument)?,
        tuning: command.tuning,
        capo,
        bars: vec![Bar::empty(); song.bars.len()],
    };
    song.tracks.insert(index, track);
    Ok(numbered(index))
}

pub(super) fn delete_track(
    song: &mut Song,
    command: &DeleteTrack,
) -> Result<Applied, CommandError> {
    let index = track_index(song, command.track)?;
    if song.tracks.len() == 1 {
        return Err(CommandError::CannotDeleteLastTrack);
    }
    song.tracks.remove(index);
    Ok(Applied::default())
}

pub(super) fn move_track(song: &mut Song, command: &MoveTrack) -> Result<Applied, CommandError> {
    let from = track_index(song, command.track)?;
    let to = track_index(song, command.to)?;
    let track = song.tracks.remove(from);
    song.tracks.insert(to, track);
    Ok(numbered(to))
}

pub(super) fn set_voices_enabled(
    song: &mut Song,
    command: &SetVoicesEnabled,
) -> Result<Applied, CommandError> {
    if !command.enabled {
        if let Some((track, bar)) = first_extra_note(song) {
            return Err(CommandError::VoicesInUse { track, bar });
        }
        // What is left in voices 2 to 4 is rests only.
        for bar in song.tracks.iter_mut().flat_map(|track| &mut track.bars) {
            bar.voices.truncate(1);
        }
    }
    song.voices_enabled = command.enabled;
    Ok(Applied::default())
}

/// The first track and bar, by number, with a note in voice 2, 3 or 4.
fn first_extra_note(song: &Song) -> Option<(u32, u32)> {
    let number = |index: usize| u32::try_from(index).expect("index fits u32") + 1;
    song.tracks.iter().enumerate().find_map(|(track, data)| {
        let bar = data.bars.iter().position(|bar| {
            bar.voices
                .iter()
                .skip(1)
                .flat_map(|voice| &voice.beats)
                .any(|beat| beat.content.notes().next().is_some())
        })?;
        Some((number(track), number(bar)))
    })
}

fn numbered(index: usize) -> Applied {
    Applied {
        track: Some(u32::try_from(index).expect("track index fits u32") + 1),
        ..Applied::default()
    }
}
