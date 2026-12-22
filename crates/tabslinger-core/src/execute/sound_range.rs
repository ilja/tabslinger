//! A sound over a range of beats. A mark holds until the next one, so bounding it takes a
//! second mark that gives the music after the range the sound it had.

use super::range::Target;
use crate::{Bar, Fraction, Song, TrackSound};

/// A place in the song, in reading order: bar and position.
type Instant = (usize, Fraction);

/// Mark `sound` from the beat at `from` through beat `last` of its voice. None takes the marks
/// of the range away. Either way the marks of every voice inside go, and the first beat after
/// the range keeps the sound it had.
pub(super) fn set_over(
    song: &mut Song,
    from: &Target,
    last: (usize, usize),
    sound: Option<TrackSound>,
) {
    let track = &mut song.tracks[from.track];
    let start = (from.bar, from.at.pos);
    let voice = &track.bars[last.0].voices[from.voice];
    let end = (
        last.0,
        voice.starts()[last.1] + voice.beats[last.1].duration.length(),
    );
    let after = first_beat_from(&track.bars, end)
        .map(|(at, voice, beat)| (at, voice, beat, track.sound_at(at.0, at.1)));

    for (bar, data) in track
        .bars
        .iter_mut()
        .enumerate()
        .take(end.0 + 1)
        .skip(start.0)
    {
        for voice in &mut data.voices {
            let starts = voice.starts();
            for (pos, beat) in starts.into_iter().zip(&mut voice.beats) {
                if (start..end).contains(&(bar, pos)) {
                    beat.marks.sound = None;
                }
            }
        }
    }
    track.bars[from.bar].voices[from.voice].beats[from.beat]
        .marks
        .sound = sound;

    if let Some((at, voice, beat, held)) = after {
        // A beat with its own mark, in any voice, still sounds as it did.
        if track.sound_at(at.0, at.1) != held {
            track.bars[at.0].voices[voice].beats[beat].marks.sound = Some(held);
        }
    }
}

/// The first beat at or past `from`, of the lowest voice that has one there, as
/// (instant, voice, beat).
fn first_beat_from(bars: &[Bar], from: Instant) -> Option<(Instant, usize, usize)> {
    bars.iter()
        .enumerate()
        .skip(from.0)
        .find_map(|(bar, data)| {
            data.voices
                .iter()
                .enumerate()
                .filter_map(|(voice, data)| {
                    let (beat, pos) = data
                        .starts()
                        .into_iter()
                        .enumerate()
                        .find(|&(_, pos)| (bar, pos) >= from)?;
                    Some(((bar, pos), voice, beat))
                })
                .min()
        })
}
