//! make_tuplet, remove_tuplet, insert_time and delete_time.

use std::ops::RangeInclusive;

use super::passage::{join_staff_signs, marks_after, marks_before};
use super::place::{PieceLocation, Placement, plan_pieces, position, split_beat};
use super::range::{Target, target};
use super::{Applied, Replaced, validate_pos};
use crate::{
    Beat, BeatContent, BeatMarks, BeatPosition, CommandError, DeleteTime, Duration, Fraction,
    InsertTime, MakeTuplet, RemoveTuplet, Song, TupletGroup, Tuplets, Voice, gap_durations,
    tuplet_groups,
};

/// The time commands' view of the beat's voice.
impl Target {
    fn voice<'a>(&self, song: &'a Song) -> &'a Voice {
        &song.tracks[self.track].bars[self.bar].voices[self.voice]
    }

    fn voice_mut<'a>(&self, song: &'a mut Song) -> &'a mut Voice {
        &mut song.tracks[self.track].bars[self.bar].voices[self.voice]
    }

    fn position(&self, pos: Fraction) -> BeatPosition {
        position(self.at.track, self.bar, self.at.voice, pos)
    }
}

pub(super) fn execute_make_tuplet(
    song: &mut Song,
    command: &MakeTuplet,
) -> Result<Applied, CommandError> {
    let target = target(song, command.at)?;
    validate_pos(&song.bars, target.bar, command.at.bar, command.at.pos)?;
    validate_pos(&song.bars, target.bar, command.at.bar, command.to_pos)?;
    if command.to_pos < command.at.pos {
        return Err(CommandError::InvalidRange);
    }
    let voice = target.voice(song);
    let last = voice
        .starts()
        .iter()
        .rposition(|&start| start <= command.to_pos)
        .expect("the range starts on a beat");
    let range = target.beat..=last;
    let groups = tuplet_groups(voice);
    if let Some(cut) = groups.iter().find(|group| takes_part(&range, group)) {
        return Err(CommandError::SplitsTuplet {
            bar: command.at.bar,
            pos: voice.starts()[cut.first_beat],
        });
    }
    // The new tuplet goes inside the groups that hold the whole range.
    let level = groups
        .iter()
        .filter(|group| group.first_beat <= *range.start() && group.last_beat >= *range.end())
        .count();
    let tuplet = command.tuplet;
    let beats = voice.beats[range.clone()]
        .iter()
        .map(|beat| {
            let refused = CommandError::InvalidTuplet {
                n: tuplet.n(),
                m: tuplet.m(),
            };
            // A gap that no note value writes can be in no tuplet.
            if !beat.duration.base.is_note_value() {
                return Err(refused);
            }
            let mut beat = beat.clone();
            beat.duration.tuplets = beat
                .duration
                .tuplets
                .inserted(level, tuplet)
                .ok_or(refused)?;
            Ok(beat)
        })
        .collect::<Result<Vec<_>, CommandError>>()?;
    let outer = voice.beats[target.beat].duration.tuplets.outer(level);
    relay(song, &target, last, beats, outer)
}

/// True when `range` holds some beats of `group`, and neither holds the whole of the other.
fn takes_part(range: &RangeInclusive<usize>, group: &TupletGroup) -> bool {
    let (first, last) = (*range.start(), *range.end());
    let shares = group.first_beat <= last && group.last_beat >= first;
    let holds_group = first <= group.first_beat && group.last_beat <= last;
    let inside_group = group.first_beat <= first && last <= group.last_beat;
    shares && !holds_group && !inside_group
}

pub(super) fn execute_remove_tuplet(
    song: &mut Song,
    command: &RemoveTuplet,
) -> Result<Applied, CommandError> {
    let target = target(song, command.at)?;
    validate_pos(&song.bars, target.bar, command.at.bar, command.at.pos)?;
    let voice = target.voice(song);
    let tuplets = voice.beats[target.beat].duration.tuplets;
    let Some(level) = tuplets.depth().checked_sub(1) else {
        return Err(CommandError::NoTuplet {
            bar: command.at.bar,
            pos: command.at.pos,
        });
    };
    let group = tuplet_groups(voice)
        .into_iter()
        .find(|group| {
            group.level == level && (group.first_beat..=group.last_beat).contains(&target.beat)
        })
        .expect("every tuplet beat is in a group of its level");
    let beats: Vec<Beat> = voice.beats[group.first_beat..=group.last_beat]
        .iter()
        .map(|beat| {
            let mut beat = beat.clone();
            beat.duration.tuplets = beat.duration.tuplets.removed(level);
            beat
        })
        .collect();
    let first = Target {
        beat: group.first_beat,
        ..target
    };
    relay(song, &first, group.last_beat, beats, tuplets.outer(level))
}

/// Put `beats` where beats `target.beat ..= last` were, one after the other. Time they free
/// becomes rests in the tuplets `outer`; time they add is taken from later beats, across the
/// barline when needed. A bar that is already too long keeps all of them.
fn relay(
    song: &mut Song,
    target: &Target,
    last: usize,
    beats: Vec<Beat>,
    outer: Tuplets,
) -> Result<Applied, CommandError> {
    let voice = target.voice(song);
    let starts = voice.starts();
    let start = starts[target.beat];
    let old_end = starts[last] + voice.beats[last].duration.length();
    let beside = Some(beats[0].duration);
    let too_long = voice.length() > song.bars[target.bar].meter.length();

    let mut here = Vec::new();
    let mut later = Vec::new();
    let (mut bar, mut pos) = (target.bar, start);
    for beat in beats {
        let pieces = if too_long {
            vec![PieceLocation::whole(bar, pos, beat.duration)]
        } else {
            plan_pieces(&song.bars, bar, pos, beat.duration)?
        };
        for (piece, part) in split_beat(&beat, pieces) {
            (bar, pos) = (piece.bar, piece.start + part.duration.length());
            if piece.bar == target.bar {
                here.push(part);
            } else {
                later.push((piece, part));
            }
        }
    }

    let new_end = here
        .iter()
        .fold(start, |end, beat| end + beat.duration.length());
    let voice = target.voice(song);
    let mut consumed = last;
    while consumed + 1 < voice.beats.len() && starts[consumed + 1] < new_end {
        consumed += 1;
    }
    let mut applied = Applied::default();
    for index in last + 1..=consumed {
        applied.replaced.push(Replaced::Beat {
            at: target.position(starts[index]),
            beat: voice.beats[index].clone(),
        });
    }
    let consumed_end = starts[consumed] + voice.beats[consumed].duration.length();
    let inside = if new_end < old_end {
        Duration {
            tuplets: outer,
            ..voice.beats[target.beat].duration
        }
    } else {
        voice.beats[consumed].duration
    };
    let freed = consumed_end.max(old_end) - new_end;
    let mut left = rests(new_end, freed, Some(inside), beside);
    let bars = &song.tracks[target.track].bars;
    let before = here
        .last()
        .or_else(|| voice.beats[..target.beat].last())
        .map(|beat| beat.marks.clone())
        .or_else(|| marks_before(bars, target.bar, target.voice));
    if new_end > old_end {
        // What is left of the last beat taken stays under its signs.
        for rest in &mut left {
            rest.marks.take_staff_signs(&voice.beats[consumed].marks);
        }
    } else if let Some(over) = starts.iter().rposition(|&start| start <= new_end) {
        join_staff_signs(&mut left, before.as_ref(), Some(&voice.beats[over].marks));
    }
    let after = voice
        .beats
        .get(consumed + 1)
        .map(|beat| beat.marks.clone())
        .or_else(|| marks_after(bars, target.bar, target.voice));
    join_staff_signs(&mut left, before.as_ref(), after.as_ref());
    here.extend(left);
    target
        .voice_mut(song)
        .beats
        .splice(target.beat..=consumed, here);

    let mut placement = Placement::new(song, target.track, target.voice, target.at);
    placement.place_pieces(later);
    applied.replaced.extend(placement.into_applied().replaced);
    Ok(applied)
}

fn rests(
    start: Fraction,
    span: Fraction,
    inside: Option<Duration>,
    beside: Option<Duration>,
) -> Vec<Beat> {
    gap_durations(start, span, inside, beside)
        .into_iter()
        .map(Beat::rest)
        .collect()
}

/// A positive length on the time grid that fits the bar.
fn validate_time(length: Fraction, meter: Fraction) -> Result<(), CommandError> {
    if length.is_on_time_grid() && length > Fraction::ZERO && length <= meter {
        Ok(())
    } else {
        Err(CommandError::InvalidTime { length })
    }
}

pub(super) fn execute_insert_time(
    song: &mut Song,
    command: &InsertTime,
) -> Result<Applied, CommandError> {
    let target = target(song, command.at)?;
    validate_pos(&song.bars, target.bar, command.at.bar, command.at.pos)?;
    let meter = song.bars[target.bar].meter.length();
    validate_time(command.length, meter)?;
    let voice = target.voice(song);
    let starts = voice.starts();
    let start = command.at.pos;
    let old_length = voice.length();
    let room = command.length.min(meter - start);
    let mut beats = voice.beats[..target.beat].to_vec();
    let mut inserted = rests(start, room, None, None);
    // Time put inside a marked passage belongs to it.
    let bars = &song.tracks[target.track].bars;
    let before = beats
        .last()
        .map(|beat| beat.marks.clone())
        .or_else(|| marks_before(bars, target.bar, target.voice));
    let after = voice.beats.get(target.beat).map(|beat| &beat.marks);
    join_staff_signs(&mut inserted, before.as_ref(), after);
    let inserted_count = inserted.len();
    beats.extend(inserted);

    let mut applied = Applied::default();
    let mut end = start + room;
    for (index, beat) in voice.beats.iter().enumerate().skip(target.beat) {
        let next_end = end + beat.duration.length();
        if next_end > meter || !applied.replaced.is_empty() {
            applied.replaced.push(Replaced::Beat {
                at: target.position(starts[index]),
                beat: beat.clone(),
            });
        } else {
            beats.push(beat.clone());
            end = next_end;
        }
    }
    // A full bar stays full after dropping what no longer fits.
    let filled = (old_length + command.length).min(meter);
    let mut tail = rests(end, filled - end, None, None);
    let before = beats.last().map(|beat| beat.marks.clone());
    let dropped = voice.beats[beats.len() - inserted_count..].first();
    join_staff_signs(&mut tail, before.as_ref(), dropped.map(|beat| &beat.marks));
    let after = marks_after(bars, target.bar, target.voice);
    join_staff_signs(&mut tail, before.as_ref(), after.as_ref());
    beats.extend(tail);
    target.voice_mut(song).beats = beats;
    Ok(applied)
}

pub(super) fn execute_delete_time(
    song: &mut Song,
    command: &DeleteTime,
) -> Result<Applied, CommandError> {
    let target = target(song, command.at)?;
    validate_time(command.length, song.bars[target.bar].meter.length())?;
    let voice = target.voice(song);
    let starts = voice.starts();
    let cut_end = command.at.pos + command.length;
    let last = starts
        .iter()
        .rposition(|&start| start < cut_end)
        .expect("the cut starts on a beat");
    let mut applied = Applied::default();
    for index in target.beat..=last {
        let beat = &voice.beats[index];
        if beat.content != BeatContent::Rest || beat.marks != BeatMarks::default() {
            applied.replaced.push(Replaced::Beat {
                at: target.position(starts[index]),
                beat: beat.clone(),
            });
        }
    }
    // What the cut leaves of its last beat stays as a rest.
    let last_end = starts[last] + voice.beats[last].duration.length();
    let cut = voice.beats[last].duration;
    let remainder = if last_end > cut_end {
        let mut remainder = rests(command.at.pos, last_end - cut_end, Some(cut), None);
        for rest in &mut remainder {
            rest.marks.take_staff_signs(&voice.beats[last].marks);
        }
        remainder
    } else {
        Vec::new()
    };
    target
        .voice_mut(song)
        .beats
        .splice(target.beat..=last, remainder);
    song.tracks[target.track].bars[target.bar].trim_voices();
    Ok(applied)
}
