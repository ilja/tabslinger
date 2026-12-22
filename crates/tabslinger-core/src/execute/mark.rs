//! set_mark, clear_mark, set_repeat and set_ending.

use super::range::{range_beats, target};
use super::{Applied, bar_index, sound_range};
use crate::{
    Bar, Barre, BeatMarks, BeatPosition, ClearMark, CommandError, Mark, MarkKind, RangeEnd,
    SetEnding, SetMark, SetRepeat, Song, Swell, TrackSound,
};

pub(super) fn execute_set_mark(
    song: &mut Song,
    command: &SetMark,
) -> Result<Applied, CommandError> {
    if let (Some(to), &Mark::Sound { sound }) = (command.to, &command.mark) {
        return set_sound_over(song, command.at, to, Some(sound));
    }
    if let &Mark::Swell { shape } = &command.mark {
        return set_swell(song, command.at, command.to, shape);
    }
    change_marks(
        song,
        command.at,
        command.to,
        command.mark.kind(),
        |marks| match command.mark.clone() {
            Mark::Dynamic { level } => marks.dynamic = Some(level),
            Mark::Hairpin { direction } => marks.hairpin = Some(direction),
            Mark::Fermata => marks.fermata = true,
            Mark::ChordName { name } => marks.chord_name = Some(name),
            Mark::Text { text } => marks.text = Some(text),
            Mark::Barre { fret, half } => marks.barre = Some(Barre { fret, half }),
            Mark::Octave { shift } => marks.octave = Some(shift),
            Mark::Swell { .. } => unreachable!("set_swell takes it"),
            Mark::Wah { pedal } => marks.wah = Some(pedal),
            Mark::Sound { sound } => marks.sound = Some(sound),
        },
    )
}

/// One swell from the beat on: with `to`, the later beats join the first.
fn set_swell(
    song: &mut Song,
    at: BeatPosition,
    to: Option<RangeEnd>,
    shape: Swell,
) -> Result<Applied, CommandError> {
    let mut joined = false;
    change_marks(song, at, to, MarkKind::Swell, |marks| {
        marks.swell = Some(shape);
        marks.swell_joined = std::mem::replace(&mut joined, true);
    })
}

/// A sound mark with `to` covers that range only; without it, it holds from its beat on.
fn set_sound_over(
    song: &mut Song,
    at: BeatPosition,
    to: RangeEnd,
    sound: Option<TrackSound>,
) -> Result<Applied, CommandError> {
    let target = target(song, at)?;
    let beats = range_beats(song, &target, Some(to))?;
    let last = *beats.last().expect("a range holds its first beat");
    sound_range::set_over(song, &target, last, sound);
    Ok(Applied::default())
}

pub(super) fn execute_clear_mark(
    song: &mut Song,
    command: &ClearMark,
) -> Result<Applied, CommandError> {
    if let (Some(to), MarkKind::Sound) = (command.to, command.kind) {
        return set_sound_over(song, command.at, to, None);
    }
    change_marks(
        song,
        command.at,
        command.to,
        command.kind,
        |marks| match command.kind {
            MarkKind::Dynamic => marks.dynamic = None,
            MarkKind::Hairpin => marks.hairpin = None,
            MarkKind::Fermata => marks.fermata = false,
            MarkKind::ChordName => marks.chord_name = None,
            MarkKind::Text => marks.text = None,
            MarkKind::Barre => marks.barre = None,
            MarkKind::Octave => marks.octave = None,
            MarkKind::Swell => (marks.swell, marks.swell_joined) = (None, false),
            MarkKind::Wah => marks.wah = None,
            MarkKind::Sound => marks.sound = None,
        },
    )
}

/// Run `change` on the marks of the beat at `at`, or of every beat up to `to` for a mark that runs over beats.
fn change_marks(
    song: &mut Song,
    at: BeatPosition,
    to: Option<RangeEnd>,
    kind: MarkKind,
    mut change: impl FnMut(&mut BeatMarks),
) -> Result<Applied, CommandError> {
    let target = target(song, at)?;
    let ranged = matches!(
        kind,
        MarkKind::Hairpin | MarkKind::Barre | MarkKind::Octave | MarkKind::Swell
    );
    if to.is_some() && !ranged {
        return Err(CommandError::RangeNotAllowed);
    }
    for (bar, beat) in range_beats(song, &target, to)? {
        change(&mut song.tracks[target.track].bars[bar].voices[target.voice].beats[beat].marks);
        if matches!(kind, MarkKind::Sound | MarkKind::Wah) {
            settle_held(
                &mut song.tracks[target.track].bars[bar],
                (target.voice, beat),
                kind,
            );
        }
        if matches!(kind, MarkKind::Barre | MarkKind::Octave | MarkKind::Swell) {
            settle_staff_sign(
                &mut song.tracks[target.track].bars[bar],
                (target.voice, beat),
                kind,
            );
        }
    }
    Ok(Applied::default())
}

/// The other voices give up a sound or wah mark at the same instant that no longer says what
/// the beat says, so that two never disagree. A cleared mark takes them all.
fn settle_held(bar: &mut Bar, (voice, beat): (usize, usize), kind: MarkKind) {
    let pos = bar.voices[voice].starts()[beat];
    let kept = bar.voices[voice].beats[beat].marks.clone();
    for (other, data) in bar.voices.iter_mut().enumerate() {
        if other == voice {
            continue;
        }
        if let Some(beat) = data.beat_at(pos) {
            let marks = &mut data.beats[beat].marks;
            match kind {
                MarkKind::Sound => {
                    marks.sound = marks.sound.filter(|&sound| Some(sound) == kept.sound);
                }
                MarkKind::Wah => marks.wah = marks.wah.filter(|&wah| Some(wah) == kept.wah),
                _ => {}
            }
        }
    }
}

/// The other voices give up a barre, octave sign or swell over the same time that no longer
/// says what the beat says, as one guitar has one. A cleared one takes them all.
fn settle_staff_sign(bar: &mut Bar, (voice, beat): (usize, usize), kind: MarkKind) {
    let start = bar.voices[voice].starts()[beat];
    let end = start + bar.voices[voice].beats[beat].duration.length();
    let kept = bar.voices[voice].beats[beat].marks.clone();
    for (other, data) in bar.voices.iter_mut().enumerate() {
        if other == voice {
            continue;
        }
        let starts = data.starts();
        for (data, from) in data.beats.iter_mut().zip(starts) {
            if from < end && start < from + data.duration.length() {
                let marks = &mut data.marks;
                match kind {
                    MarkKind::Barre => {
                        marks.barre = marks.barre.filter(|&barre| Some(barre) == kept.barre);
                    }
                    MarkKind::Swell => {
                        marks.swell = marks.swell.filter(|&swell| Some(swell) == kept.swell);
                    }
                    MarkKind::Octave => {
                        marks.octave = marks.octave.filter(|&sign| Some(sign) == kept.octave);
                    }
                    _ => {}
                }
            }
        }
    }
}

pub(super) fn execute_set_repeat(
    song: &mut Song,
    command: &SetRepeat,
) -> Result<Applied, CommandError> {
    let bar = bar_index(song, command.bar)?;
    let master = &mut song.bars[bar];
    if let Some(start) = command.start {
        master.repeat_start = start;
    }
    match command.end {
        Some(None | Some(false)) => master.repeat_end = None,
        end => {
            if end.is_some() || command.count.is_some() {
                let twice = crate::PlayCount::new(2).expect("2 is a play count");
                let count = command.count.or(master.repeat_end).unwrap_or(twice);
                master.repeat_end = Some(count);
            }
        }
    }
    Ok(Applied::default())
}

pub(super) fn execute_set_ending(
    song: &mut Song,
    command: &SetEnding,
) -> Result<Applied, CommandError> {
    let last_bar = command.last_bar.unwrap_or(command.bar);
    let bars = song.bars.len();
    let valid = command.bar >= 1
        && command.bar <= last_bar
        && usize::try_from(last_bar).is_ok_and(|last| last <= bars);
    if !valid {
        return Err(CommandError::InvalidBarRange {
            first: command.bar,
            last: last_bar,
            bars,
        });
    }
    let first = bar_index(song, command.bar)?;
    let last = bar_index(song, last_bar)?;
    for master in &mut song.bars[first..=last] {
        master.ending = command.numbers;
    }
    Ok(Applied::default())
}
