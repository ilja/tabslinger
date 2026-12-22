//! Turning one track into timed string events.
//!
//! The beats of each voice become strikes with their times, the strikes become tones on the
//! strings, and each tone becomes events, cut where the next tone takes its string.

mod attack;
mod emit;
mod loudness;
mod offset;
mod sounds;
mod strikes;
mod strokes;
mod tone;
mod tones;

use tabslinger_core::Song;

use crate::{SongPos, Speed, TimeMap, TrackEvents};

/// What to play, and how.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScheduleOptions {
    /// Where play starts, at the first time the repeats reach it. Event times count from here.
    pub from: SongPos,
    /// Where play stops: the first time this place is reached after `from`. None is the end.
    pub to: Option<SongPos>,
    pub speed: Speed,
}

/// The events of track `track` (from 0) of `song`, at their written times and strengths. The
/// instrument adds the small differences of a human player.
///
/// # Panics
/// When the song has no such track.
pub fn schedule(song: &Song, track: usize, options: &ScheduleOptions) -> TrackEvents {
    let map = TimeMap::new(song, options.speed);
    let span = map.span(options.from, options.to);
    let strikes = strikes::strikes(song, track, &map, span);
    let sounds = sounds::sounds(&song.tracks[track], &strikes, &map, span);
    let tones = tones::tones(&song.tracks[track], &strikes);
    TrackEvents {
        sounds,
        ..emit::events(tones, span)
    }
}
