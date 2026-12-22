//! Turning one track into timed string events.
//!
//! The beats of each voice become strikes with their times, the strikes become tones on the
//! strings, and each tone becomes events, cut where the next tone takes its string.

mod attack;
mod emit;
mod loudness;
mod offset;
mod pedals;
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

/// The part of the song to schedule, in seconds of its time map.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Span {
    /// Where event times count from; before `start` when something leads into its beat.
    pub zero: f64,
    /// Beats from here on are played,
    pub start: f64,
    /// up to those that start here.
    pub end: f64,
}

/// A beat that is led into: when it starts and how long before it the sound begins.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LeadIn {
    pub beat: f64,
    pub seconds: f64,
}

/// The events of track `track` (from 0) of `song`, at their written times and strengths. The
/// instrument adds the small differences of a human player. A rake or grace notes before the
/// first beat come first, and the beat that much later.
///
/// # Panics
/// When the song has no such track.
pub fn schedule(song: &Song, track: usize, options: &ScheduleOptions) -> TrackEvents {
    let map = TimeMap::new(song, options.speed);
    let (start, end) = map.span(options.from, options.to);
    let zero = start - map.lead_in(song, options.from);
    schedule_span(song, track, &map, Span { zero, start, end }).0
}

/// [`schedule`] of a span of `map`, with the lead-ins the events have.
pub(crate) fn schedule_span(
    song: &Song,
    track: usize,
    map: &TimeMap,
    span: Span,
) -> (TrackEvents, Vec<LeadIn>) {
    let strikes = strikes::strikes(song, track, map, span);
    let lead_ins = strikes
        .iter()
        .flatten()
        .filter(|strike| strike.grace)
        .map(|strike| {
            let beat = map.seconds(strike.played, strike.pos);
            LeadIn {
                beat,
                seconds: beat - strike.start,
            }
        })
        .collect();
    let sounds = sounds::sounds(&song.tracks[track], &strikes, map, span);
    let tones = tones::tones(&song.tracks[track], &strikes);
    let pedals::Controls {
        volume,
        wah,
        fade_ends,
    } = pedals::pedals(song, track, map, span);
    let events = TrackEvents {
        sounds,
        volume,
        wah,
        ..emit::events(tones, &fade_ends, (span.zero, span.end))
    };
    (events, lead_ins)
}
