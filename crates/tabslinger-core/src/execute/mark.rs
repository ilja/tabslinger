//! set_mark, clear_mark, set_repeat and set_ending.

use super::range::{range_beats, target};
use super::{Applied, settings};
use crate::{
    BeatMarks, BeatPosition, ClearMark, CommandError, Mark, MarkKind, RangeEnd, SetEnding, SetMark,
    SetRepeat, Song,
};

pub(super) fn execute_set_mark(
    song: &mut Song,
    command: &SetMark,
) -> Result<Applied, CommandError> {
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
        },
    )
}

pub(super) fn execute_clear_mark(
    song: &mut Song,
    command: &ClearMark,
) -> Result<Applied, CommandError> {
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
        },
    )
}

/// Run `change` on the marks of the beat at `at`, or of every beat up to `to` for a hairpin.
fn change_marks(
    song: &mut Song,
    at: BeatPosition,
    to: Option<RangeEnd>,
    kind: MarkKind,
    change: impl Fn(&mut BeatMarks),
) -> Result<Applied, CommandError> {
    let target = target(song, at)?;
    if to.is_some() && kind != MarkKind::Hairpin {
        return Err(CommandError::RangeNotAllowed);
    }
    for (bar, beat) in range_beats(song, &target, to)? {
        change(&mut song.tracks[target.track].bars[bar].voices[target.voice].beats[beat].marks);
    }
    Ok(Applied::default())
}

pub(super) fn execute_set_repeat(
    song: &mut Song,
    command: &SetRepeat,
) -> Result<Applied, CommandError> {
    let bar = settings::master_index(song, command.bar)?;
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
    let first = settings::master_index(song, command.bar)?;
    let last = settings::master_index(song, last_bar)?;
    for master in &mut song.bars[first..=last] {
        master.ending = command.numbers;
    }
    Ok(Applied::default())
}
