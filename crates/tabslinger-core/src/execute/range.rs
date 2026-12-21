//! The beat a command names, and the range of beats it may reach from there.

use super::{find_beat, no_beat_at, resolve_bar_voice, validate_pos};
use crate::{BeatPosition, CommandError, RangeEnd, Song};

/// Where a command's beat is: the indices and its place in the voice.
#[derive(Clone, Copy)]
pub(super) struct Target {
    pub(super) track: usize,
    pub(super) bar: usize,
    pub(super) voice: usize,
    pub(super) beat: usize,
    pub(super) at: BeatPosition,
}

pub(super) fn target(song: &Song, at: BeatPosition) -> Result<Target, CommandError> {
    let (track, bar, voice) = resolve_bar_voice(song, at)?;
    validate_pos(&song.bars, bar, at.bar, at.pos)?;
    let bar_data = &song.tracks[track].bars[bar];
    let beat = find_beat(bar_data, voice, at.pos).ok_or_else(|| no_beat_at(at, bar_data, voice))?;
    Ok(Target {
        track,
        bar,
        voice,
        beat,
        at,
    })
}

/// Every beat from the command's beat through the beat at `to`, as (bar, beat) indices; just
/// the command's beat without `to`.
pub(super) fn range_beats(
    song: &Song,
    from: &Target,
    to: Option<RangeEnd>,
) -> Result<Vec<(usize, usize)>, CommandError> {
    let Some(to) = to else {
        return Ok(vec![(from.bar, from.beat)]);
    };
    let end = target(
        song,
        BeatPosition {
            bar: to.bar,
            pos: to.pos,
            ..from.at
        },
    )?;
    let (first, last) = ((from.bar, from.beat), (end.bar, end.beat));
    if last < first {
        return Err(CommandError::InvalidRange);
    }
    let bars = &song.tracks[from.track].bars;
    Ok((first.0..=last.0)
        .flat_map(|bar| {
            let count = bars[bar]
                .voices
                .get(from.voice)
                .map_or(0, |voice| voice.beats.len());
            (0..count).map(move |beat| (bar, beat))
        })
        .filter(|beat| (first..=last).contains(beat))
        .collect())
}
