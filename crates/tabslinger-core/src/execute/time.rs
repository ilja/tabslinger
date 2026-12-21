//! make_tuplet, remove_tuplet, insert_time and delete_time.

use super::place::{Placement, plan_pieces, position, split_beat};
use super::{Applied, Replaced, find_beat, no_beat_at, resolve_bar_voice, validate_pos};
use crate::{
    Beat, BeatContent, BeatPosition, CommandError, DeleteTime, Duration, Fraction, InsertTime,
    MakeTuplet, RemoveTuplet, Song, Tuplets, Voice, gap_durations, tuplet_groups,
};

/// Where a command's beat is: the indices and its place in the voice.
#[derive(Clone, Copy)]
struct Target {
    track: usize,
    bar: usize,
    voice: usize,
    beat: usize,
    at: BeatPosition,
}

fn target(song: &Song, at: BeatPosition) -> Result<Target, CommandError> {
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
    // The new tuplet goes inside the groups that hold the whole range.
    let level = tuplet_groups(voice)
        .iter()
        .filter(|group| group.first_beat <= *range.start() && group.last_beat >= *range.end())
        .count();
    let tuplet = command.tuplet;
    let beats = voice.beats[range.clone()]
        .iter()
        .map(|beat| {
            let mut beat = beat.clone();
            beat.duration.tuplets = beat.duration.tuplets.inserted(level, tuplet).ok_or(
                CommandError::InvalidTuplet {
                    n: tuplet.n(),
                    m: tuplet.m(),
                },
            )?;
            Ok(beat)
        })
        .collect::<Result<Vec<_>, CommandError>>()?;
    let outer = voice.beats[target.beat].duration.tuplets.outer(level);
    relay(song, &target, last, beats, outer)
}

pub(super) fn execute_remove_tuplet(
    song: &mut Song,
    command: &RemoveTuplet,
) -> Result<Applied, CommandError> {
    let target = target(song, command.at)?;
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
/// barline when needed.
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

    let mut here = Vec::new();
    let mut later = Vec::new();
    let (mut bar, mut pos) = (target.bar, start);
    for beat in beats {
        let pieces = plan_pieces(&song.bars, bar, pos, beat.duration)?;
        for (piece, part) in split_beat(&beat, pieces) {
            (bar, pos) = (piece.bar, piece.start + part.duration.length());
            if piece.bar == target.bar {
                here.push(part);
            } else {
                later.push((piece.bar, piece.start, part));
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
    here.extend(rests(new_end, freed, Some(inside), beside));
    target
        .voice_mut(song)
        .beats
        .splice(target.beat..=consumed, here);

    let mut placement = Placement::new(song, target.track, target.voice, target.at);
    for (bar, start, beat) in later {
        placement.place(bar, start, beat);
    }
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
    let meter = song.bars[target.bar].meter.length();
    validate_time(command.length, meter)?;
    let voice = target.voice(song);
    let starts = voice.starts();
    let start = command.at.pos;
    let old_length = voice.length();
    let room = command.length.min(meter - start);
    let mut beats = voice.beats[..target.beat].to_vec();
    beats.extend(rests(start, room, None, None));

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
    beats.extend(rests(end, filled - end, None, None));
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
        if beat.content != BeatContent::Rest {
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
        rests(command.at.pos, last_end - cut_end, Some(cut), None)
    } else {
        Vec::new()
    };
    target
        .voice_mut(song)
        .beats
        .splice(target.beat..=last, remainder);
    Ok(applied)
}
