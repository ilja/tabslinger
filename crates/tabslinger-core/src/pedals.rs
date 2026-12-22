//! What the volume knob and the wah pedal do along a track, in written places. Both hold for
//! the whole guitar, whichever voice carries the mark.

use crate::{Bar, Fraction, Swell, Track, Wah};

/// The longest the pedal takes to move to the next mark, in whole notes.
const GLIDE: (i64, i64) = (1, 4);

/// A stretch over which a control moves in a straight line, from `start` at `from` to `end` at
/// `to`. None is a wah that is off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PedalSegment {
    pub from: Fraction,
    pub to: Fraction,
    pub start: Option<f64>,
    pub end: Option<f64>,
}

impl PedalSegment {
    fn value(&self, at: Fraction) -> Option<f64> {
        let (start, end) = (self.start?, self.end?);
        let share = (at - self.from).as_f64() / (self.to - self.from).as_f64();
        Some(start + (end - start) * share)
    }

    fn holding(from: Fraction, to: Fraction, value: Option<f64>) -> Self {
        Self {
            from,
            to,
            start: value,
            end: value,
        }
    }
}

/// One control along the whole track.
#[derive(Clone, Debug, PartialEq)]
pub struct PedalLine {
    /// Start of each bar, and the end of the last, in whole notes from the start of the score.
    bar_starts: Vec<Fraction>,
    /// In time order, without gaps, over the whole score.
    segments: Vec<PedalSegment>,
}

impl PedalLine {
    /// The value at `pos` of bar `bar` (from 0).
    pub fn at(&self, bar: usize, pos: Fraction) -> Option<f64> {
        let at = self.bar_starts[bar] + pos;
        let next = self.segments.partition_point(|segment| segment.to <= at);
        let segment = self.segments.get(next).or_else(|| self.segments.last())?;
        segment.value(at.min(segment.to))
    }

    /// The segments that lie in bar `bar`, cut at its ends, with positions in the bar.
    pub fn in_bar(&self, bar: usize) -> impl Iterator<Item = PedalSegment> + '_ {
        let (start, end) = (self.bar_starts[bar], self.bar_starts[bar + 1]);
        let first = self.segments.partition_point(|segment| segment.to <= start);
        self.segments[first..]
            .iter()
            .take_while(move |segment| segment.from < end)
            .map(move |segment| {
                let (from, to) = (segment.from.max(start), segment.to.min(end));
                PedalSegment {
                    from: from - start,
                    to: to - start,
                    start: segment.value(from),
                    end: segment.value(to),
                }
            })
    }
}

/// Where each bar starts, and where the last ends: a bar lasts as long as its longest voice.
fn bar_starts(bars: &[Bar], meters: &[Fraction]) -> Vec<Fraction> {
    let mut at = Fraction::ZERO;
    let mut starts = vec![at];
    for (bar, &meter) in bars.iter().zip(meters) {
        let longest = bar
            .voices
            .iter()
            .map(crate::Voice::length)
            .fold(meter, Fraction::max);
        at = at + longest;
        starts.push(at);
    }
    starts
}

/// The beats of every voice with their absolute times, in time order, the first voice first.
fn beats<'a>(
    track: &'a Track,
    starts: &'a [Fraction],
) -> impl Iterator<Item = (Fraction, Fraction, &'a crate::Beat)> + 'a {
    let mut all: Vec<(Fraction, Fraction, &crate::Beat)> = Vec::new();
    for (bar, &start) in track.bars.iter().zip(starts) {
        for voice in &bar.voices {
            let mut at = start;
            for beat in &voice.beats {
                let end = at + beat.duration.length();
                all.push((at, end, beat));
                at = end;
            }
        }
    }
    // Stable, so the voices keep their order at one time.
    all.sort_by_key(|beat| beat.0);
    all.into_iter()
}

impl Track {
    /// The wah pedal along the track: 0 closed to 1 open. It moves to the next mark over at
    /// most a quarter note before it. `meters` holds the length of each bar.
    pub fn wah_line(&self, meters: &[Fraction]) -> PedalLine {
        let starts = bar_starts(&self.bars, meters);
        let end = *starts.last().expect("starts with zero");
        let mut marks: Vec<(Fraction, Option<f64>)> = Vec::new();
        for (at, _, beat) in beats(self, &starts) {
            let Some(wah) = beat.marks.wah else {
                continue;
            };
            let value = match wah {
                Wah::Open => Some(1.0),
                Wah::Closed => Some(0.0),
                Wah::Off => None,
            };
            // Of the voices at one instant the first counts.
            if marks.last().is_none_or(|last| last.0 != at) {
                marks.push((at, value));
            }
        }
        if marks.first().is_none_or(|first| first.0 > Fraction::ZERO) {
            marks.insert(0, (Fraction::ZERO, None));
        }
        let glide = Fraction::new(GLIDE.0, GLIDE.1);
        let mut segments = Vec::new();
        for (index, &(from, value)) in marks.iter().enumerate() {
            let (to, next) = marks.get(index + 1).copied().unwrap_or((end, value));
            if from >= to {
                continue;
            }
            match (value, next) {
                (Some(held), Some(next)) if held != next => {
                    let leave = if to - from > glide { to - glide } else { from };
                    if leave > from {
                        segments.push(PedalSegment::holding(from, leave, value));
                    }
                    segments.push(PedalSegment {
                        from: leave,
                        to,
                        start: value,
                        end: Some(next),
                    });
                }
                _ => segments.push(PedalSegment::holding(from, to, value)),
            }
        }
        PedalLine {
            bar_starts: starts,
            segments,
        }
    }

    /// The volume knob along the track: 1 full to 0 silent. After a fade out it stays down
    /// until the next beat that is picked. `meters` holds the length of each bar.
    pub fn volume_line(&self, meters: &[Fraction]) -> PedalLine {
        let starts = bar_starts(&self.bars, meters);
        let end = *starts.last().expect("starts with zero");
        let marked: Vec<(Fraction, Fraction, Swell, bool)> = beats(self, &starts)
            .filter_map(|(from, to, beat)| {
                Some((from, to, beat.marks.swell?, beat.marks.swell_joined))
            })
            .collect();
        // Beats that join the one before, and voices that say the same at once, are one swell.
        let mut runs: Vec<(Fraction, Fraction, Swell)> = Vec::new();
        for (from, to, swell, joined) in marked {
            match runs.last_mut() {
                Some(run) if run.2 == swell && (from < run.1 || joined && from == run.1) => {
                    run.1 = run.1.max(to);
                }
                Some(run) if from < run.1 => {
                    // Another voice says otherwise meanwhile: the first one keeps its time.
                    if to > run.1 {
                        let from = run.1;
                        runs.push((from, to, swell));
                    }
                }
                _ => runs.push((from, to, swell)),
            }
        }
        let picks: Vec<Fraction> = beats(self, &starts)
            .filter(|(_, _, beat)| beat.is_picked())
            .map(|(at, ..)| at)
            .collect();
        let mut segments = Vec::new();
        let mut at = Fraction::ZERO;
        let mut down_from: Option<Fraction> = None;
        let rest = |segments: &mut Vec<PedalSegment>,
                    at: Fraction,
                    to: Fraction,
                    down: Option<Fraction>| {
            let up = down.map(|down| {
                let next = picks.partition_point(|&pick| pick < down);
                picks.get(next).copied().unwrap_or(end)
            });
            let up = up.map_or(at, |up| up.clamp(at, to));
            if up > at {
                segments.push(PedalSegment::holding(at, up, Some(0.0)));
            }
            if to > up {
                segments.push(PedalSegment::holding(up, to, Some(1.0)));
            }
        };
        for (from, to, swell) in runs {
            if from > at {
                rest(&mut segments, at, from, down_from);
            }
            let line = |from, to, start: f64, end: f64| PedalSegment {
                from,
                to,
                start: Some(start),
                end: Some(end),
            };
            match swell {
                Swell::In => segments.push(line(from, to, 0.0, 1.0)),
                Swell::Out => segments.push(line(from, to, 1.0, 0.0)),
                Swell::Both => {
                    let half = from + (to - from) * Fraction::new(1, 2);
                    segments.push(line(from, half, 0.0, 1.0));
                    segments.push(line(half, to, 1.0, 0.0));
                }
            }
            down_from = (swell != Swell::In).then_some(to);
            at = to;
        }
        if end > at {
            rest(&mut segments, at, end, down_from);
        }
        PedalLine {
            bar_starts: starts,
            segments,
        }
    }
}

#[cfg(test)]
mod tests;
