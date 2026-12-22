//! How long what leads into a beat takes before it: a rake, or grace notes before the beat.

use tabslinger_core::{Beat, Fraction, GraceLength, GraceNote, Song};

use crate::feel::RAKE_STEP_S;

/// The written length of a grace note, where a whole note lasts `whole` seconds.
pub(crate) fn grace_seconds(grace: &GraceNote, whole: f64) -> f64 {
    let parts = match grace.length {
        GraceLength::Sixteenth => 16.0,
        GraceLength::ThirtySecond => 32.0,
        GraceLength::SixtyFourth => 64.0,
    };
    whole / parts
}

/// The longest lead-in of the beats of all tracks at `pos` in bar `bar`.
pub(crate) fn lead_in_seconds(song: &Song, bar: usize, pos: Fraction, whole: f64) -> f64 {
    let voices = song.tracks.iter().flat_map(|track| &track.bars[bar].voices);
    voices
        .filter_map(|voice| {
            let mut at = Fraction::ZERO;
            voice.beats.iter().find(|beat| {
                let starts = at;
                at = at + beat.duration.length();
                starts == pos
            })
        })
        .map(|beat| before_beat(beat, whole))
        .fold(0.0, f64::max)
}

fn before_beat(beat: &Beat, whole: f64) -> f64 {
    let rake = beat.raked_strings().len();
    if rake > 0 {
        return RAKE_STEP_S * rake as f64;
    }
    if beat.marks.grace_on_beat {
        return 0.0;
    }
    let grace = beat.marks.grace.iter();
    grace.map(|grace| grace_seconds(grace, whole)).sum()
}
