//! insert_bars, delete_bars and clear_range.

use super::{Applied, track_index, voice_index};
use crate::{Bar, ClearRange, CommandError, DeleteBars, InsertBars, MAX_BARS, MasterBar, Song};

pub(super) fn execute_insert_bars(
    song: &mut Song,
    command: &InsertBars,
) -> Result<Applied, CommandError> {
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
        repeat_start: false,
        repeat_end: None,
        ending: Default::default(),
        start_sign: None,
        end_sign: None,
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

pub(super) fn execute_delete_bars(
    song: &mut Song,
    command: &DeleteBars,
) -> Result<Applied, CommandError> {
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

pub(super) fn execute_clear_range(
    song: &mut Song,
    command: &ClearRange,
) -> Result<Applied, CommandError> {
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
        bar.trim_voices();
    }
    Ok(Applied::default())
}
