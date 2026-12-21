//! Bar-fill warnings and the plain durations that fill gaps, pad bars and split at barlines.

use serde::ser::SerializeStruct;

use crate::{Address, Bar, BarRef, Duration, Fraction, Fret, Song, Touched, Tuplet, Tuplets};

/// How a voice fills its bar.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BarFill {
    Full,
    /// Missing time, positive.
    Short(Fraction),
    /// Extra time, positive.
    Long(Fraction),
}

/// A bar-fill warning, numbered as MCP numbers it. `delta` = filled − meter: "-1/8" is short.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FillWarning {
    pub track: u32,
    pub bar: u32,
    pub voice: u32,
    pub delta: Fraction,
}

impl FillWarning {
    /// "bar_short" or "bar_long".
    pub fn code(&self) -> &'static str {
        if self.delta < Fraction::ZERO {
            "bar_short"
        } else {
            "bar_long"
        }
    }
}

impl serde::Serialize for FillWarning {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("FillWarning", 5)?;
        state.serialize_field("track", &self.track)?;
        state.serialize_field("bar", &self.bar)?;
        state.serialize_field("voice", &self.voice)?;
        state.serialize_field("code", self.code())?;
        state.serialize_field("delta", &self.delta)?;
        state.end()
    }
}

/// Warnings for the given bars (zero-based refs): voice 1 always, voices 2.. only when they
/// hold a beat. `Touched::AllBars` checks every bar of every track.
pub fn fill_warnings(song: &Song, touched: &Touched) -> Vec<FillWarning> {
    let mut refs: Vec<BarRef> = match touched {
        Touched::Bars(refs) => refs.clone(),
        Touched::AllBars => song
            .tracks
            .iter()
            .enumerate()
            .flat_map(|(track, track_data)| {
                (0..track_data.bars.len()).map(move |bar| BarRef { track, bar })
            })
            .collect(),
    };
    refs.sort_unstable();
    refs.dedup();
    let mut warnings = Vec::new();
    for bar_ref in refs {
        let Some((bar, master)) = song
            .tracks
            .get(bar_ref.track)
            .and_then(|track| track.bars.get(bar_ref.bar))
            .zip(song.bars.get(bar_ref.bar))
        else {
            continue;
        };
        let voice_count = bar.voices.len().max(1);
        for voice in 0..voice_count {
            if voice > 0 && bar.voices.get(voice).is_none_or(|v| v.beats.is_empty()) {
                continue;
            }
            let delta = match bar.fill(voice, master.meter) {
                BarFill::Full => continue,
                BarFill::Short(missing) => Fraction::ZERO - missing,
                BarFill::Long(extra) => extra,
            };
            warnings.push(FillWarning {
                track: u32::try_from(bar_ref.track).expect("track index fits u32") + 1,
                bar: u32::try_from(bar_ref.bar).expect("bar index fits u32") + 1,
                voice: u32::try_from(voice).expect("voice index fits u32") + 1,
                delta,
            });
        }
    }
    warnings
}

/// Plain note values that fill `span` from `start` (bar-relative), aligned to the beat grid.
/// Used for gap rests, padding and barline splits.
pub fn fill_durations(start: Fraction, span: Fraction) -> Vec<Duration> {
    if span <= Fraction::ZERO {
        return Vec::new();
    }
    if span.denom().count_ones() != 1 {
        return vec![gap(span)];
    }
    let mut out = Vec::new();
    let mut pos = start;
    let mut rem = span;
    while rem > Fraction::ZERO {
        let value = [1_i64, 2, 4, 8, 16, 32, 64, 128]
            .into_iter()
            .map(|denom| Fraction::new(1, denom))
            .find(|&value| value <= rem && (pos / value).denom() == 1);
        let Some(value) = value else {
            out.push(gap(rem));
            break;
        };
        out.push(gap(value));
        pos = pos + value;
        rem = rem - value;
    }
    out
}

/// Rests or split pieces for `span` from `start`. Time that belonged to a tuplet beat
/// (`inside`) stays in its tuplet. Else the gap is plain, except that a part it shares with a
/// tuplet group is written in the tuplet of the neighbouring beat (`inside` or `beside`).
pub(crate) fn gap_durations(
    start: Fraction,
    span: Fraction,
    inside: Option<Duration>,
    beside: Option<Duration>,
) -> Vec<Duration> {
    let in_tuplet = |duration: &Duration| !duration.tuplets.is_empty();
    if let Some(inside) = inside.filter(in_tuplet)
        && span <= group_length(inside)
        && let Some(durations) = written_in(inside.tuplets, span)
    {
        return durations;
    }
    let end = start + span;
    if is_binary(start) && is_binary(end) {
        return fill_durations(start, span);
    }
    // A short gap beside a new tuplet beat completes its group.
    if let Some(beside) = beside.filter(in_tuplet)
        && span <= group_length(beside)
        && let Some(durations) = written_in(beside.tuplets, span)
    {
        return durations;
    }
    let neighbour = inside
        .filter(in_tuplet)
        .or_else(|| beside.filter(in_tuplet))
        .unwrap_or(Duration {
            tuplets: Tuplet::TRIPLET.into(),
            ..Duration::plain(8)
        });
    let group = group_length(neighbour);
    // Where the group that `start` is in ends, and where the group that `end` is in starts.
    let head_end = if is_binary(start) {
        start
    } else {
        end.min(multiple_below(start, group) + group)
    };
    let tail_start = if is_binary(end) {
        end
    } else {
        head_end.max(multiple_below(end, group))
    };
    let tupled = |from: Fraction, to: Fraction| {
        written_in(neighbour.tuplets, to - from).unwrap_or_else(|| fill_durations(from, to - from))
    };
    let mut durations = tupled(start, head_end);
    durations.extend(fill_durations(head_end, tail_start - head_end));
    durations.extend(tupled(tail_start, end));
    durations
}

/// True for a whole number of some note value.
fn is_binary(value: Fraction) -> bool {
    value.denom().count_ones() == 1
}

/// The shortest binary length that holds the outermost group of a beat like `duration`.
fn group_length(duration: Duration) -> Fraction {
    let in_the_time_of = duration.tuplets.get(0).map_or(1, |tuplet| tuplet.m());
    let length = Fraction::new(in_the_time_of.into(), 1) * duration.base;
    let mut group = Fraction::new(1, 128);
    while group < length {
        group = group + group;
    }
    group
}

/// The last multiple of `step` at or before `value`.
fn multiple_below(value: Fraction, step: Fraction) -> Fraction {
    let steps = value / step;
    let whole = steps.numer().div_euclid(steps.denom());
    Fraction::new(i64::try_from(whole).expect("a bar holds few steps"), 1) * step
}

/// Note values in `tuplets` that last `span`, when there are such values.
fn written_in(tuplets: Tuplets, span: Fraction) -> Option<Vec<Duration>> {
    if tuplets.is_empty() || span <= Fraction::ZERO {
        return None;
    }
    let written = span / tuplets.ratio();
    let fits = written.denom() <= 128 && is_binary(written);
    fits.then(|| {
        fill_durations(Fraction::ZERO, written)
            .into_iter()
            .map(|duration| Duration {
                tuplets,
                ..duration
            })
            .collect()
    })
}

/// An undotted length outside any tuplet.
fn gap(base: Fraction) -> Duration {
    Duration {
        base,
        dots: 0,
        tuplets: Tuplets::NONE,
    }
}

/// Where a tie into the note at `note` (string required) would start: the note on the same
/// string, with the same numbered fret, in the beat just before it in the same voice (the last
/// beat of the previous bar when `note.beat == 0`). Ignores `tied`. `bars` is one track.
pub fn tie_source(bars: &[Bar], note: Address) -> Option<Address> {
    let string = note.string?;
    let voice = bars.get(note.bar)?.voices.get(note.voice)?;
    let beat = voice.beats.get(note.beat)?;
    let Fret::Number(fret) = beat
        .content
        .notes()
        .find(|candidate| candidate.string == string)?
        .fret
    else {
        return None;
    };
    let (previous_bar, previous_beat) = if note.beat == 0 {
        let bar = note.bar.checked_sub(1)?;
        let beats = &bars.get(bar)?.voices.get(note.voice)?.beats;
        (bar, beats.len().checked_sub(1)?)
    } else {
        (note.bar, note.beat - 1)
    };
    let has_source = bars[previous_bar].voices[note.voice].beats[previous_beat]
        .content
        .notes()
        .any(|candidate| candidate.string == string && candidate.fret == Fret::Number(fret));
    has_source.then_some(Address {
        track: note.track,
        bar: previous_bar,
        voice: note.voice,
        beat: previous_beat,
        string: Some(string),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Beat, BeatContent, Note, TimeSignature, Voice, sample_song};

    fn durations(start: (i64, i64), span: (i64, i64)) -> Vec<(i128, i128)> {
        fill_durations(
            Fraction::new(start.0, start.1),
            Fraction::new(span.0, span.1),
        )
        .into_iter()
        .map(|duration| (duration.base.numer(), duration.base.denom()))
        .collect()
    }

    #[test]
    fn fill_durations_matches_the_expected_table() {
        assert_eq!(durations((1, 8), (3, 8)), vec![(1, 8), (1, 4)]);
        assert_eq!(durations((7, 8), (1, 8)), vec![(1, 8)]);
        assert_eq!(durations((0, 1), (1, 1)), vec![(1, 1)]);
        assert_eq!(durations((0, 1), (3, 4)), vec![(1, 2), (1, 4)]);
        assert_eq!(durations((1, 4), (3, 4)), vec![(1, 4), (1, 2)]);
        assert_eq!(durations((0, 1), (1, 12)), vec![(1, 12)]);
        assert_eq!(durations((1, 12), (1, 6)), vec![(1, 6)]);
        assert_eq!(durations((0, 1), (2, 1)), vec![(1, 1), (1, 1)]);
        assert_eq!(durations((0, 1), (0, 1)), Vec::<(i128, i128)>::new());
    }

    #[test]
    fn bar_fill_reports_short_full_and_missing_voices() {
        let song = sample_song();
        let bars = &song.tracks[0].bars;
        assert_eq!(bars[0].fill(0, TimeSignature::COMMON), BarFill::Full);
        assert_eq!(
            bars[3].fill(0, TimeSignature::COMMON),
            BarFill::Short(Fraction::new(1, 8))
        );
        assert_eq!(
            bars[0].fill(1, TimeSignature::COMMON),
            BarFill::Short(Fraction::new(1, 1)),
            "missing voice"
        );
        let empty = Bar { voices: Vec::new() };
        assert_eq!(
            empty.fill(0, TimeSignature::COMMON),
            BarFill::Short(Fraction::new(1, 1))
        );
    }

    #[test]
    fn fill_warnings_report_voice_one_and_non_empty_other_voices() {
        let song = sample_song();
        let all = fill_warnings(&song, &Touched::AllBars);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].track, 1);
        assert_eq!(all[0].bar, 4);
        assert_eq!(all[0].voice, 1);
        assert_eq!(all[0].delta, Fraction::new(-1, 8));
        assert_eq!(all[0].code(), "bar_short");
        let bar_ref = BarRef { track: 0, bar: 3 };
        assert_eq!(fill_warnings(&song, &Touched::Bars(vec![bar_ref])), all);
        assert!(fill_warnings(&song, &Touched::Bars(vec![BarRef { track: 0, bar: 0 }])).is_empty());

        let rest = |denom| Beat {
            duration: Duration::plain(denom),
            content: BeatContent::Rest,
            marks: Default::default(),
        };
        let mut multi = sample_song();
        multi.tracks[0].bars = vec![
            Bar {
                voices: vec![Voice {
                    beats: vec![rest(1)],
                }],
            },
            Bar {
                voices: vec![
                    Voice {
                        beats: vec![rest(1)],
                    },
                    Voice {
                        beats: vec![rest(4)],
                    },
                    Voice { beats: Vec::new() },
                ],
            },
            Bar { voices: Vec::new() },
        ];
        multi.bars.truncate(multi.tracks[0].bars.len());
        let warnings = fill_warnings(&multi, &Touched::AllBars);
        assert_eq!(
            warnings,
            vec![
                FillWarning {
                    track: 1,
                    bar: 2,
                    voice: 2,
                    delta: Fraction::new(-3, 4),
                },
                FillWarning {
                    track: 1,
                    bar: 3,
                    voice: 1,
                    delta: Fraction::new(-1, 1),
                },
            ]
        );
        let long = FillWarning {
            track: 1,
            bar: 1,
            voice: 1,
            delta: Fraction::new(1, 16),
        };
        assert_eq!(long.code(), "bar_long");
    }

    fn single_note(beat: Beat, string: u8, fret: Fret) -> Beat {
        Beat {
            duration: beat.duration,
            content: BeatContent::Notes {
                first: Note::new(string, fret),
                others: Vec::new(),
            },
            marks: Default::default(),
        }
    }

    #[test]
    fn tie_source_finds_the_previous_beat_and_crosses_barlines() {
        let quarter = Duration::plain(4);
        let beat = |fret| Beat {
            duration: quarter,
            content: BeatContent::Notes {
                first: Note::new(2, Fret::Number(fret)),
                others: Vec::new(),
            },
            marks: Default::default(),
        };
        let bar = |beats| Bar {
            voices: vec![Voice { beats }],
        };
        let bars = vec![bar(vec![beat(9), beat(9), beat(7)]), bar(vec![beat(7)])];
        let target = Address {
            track: 0,
            bar: 0,
            voice: 0,
            beat: 1,
            string: Some(2),
        };
        assert_eq!(
            tie_source(&bars, target),
            Some(Address {
                track: 0,
                bar: 0,
                voice: 0,
                beat: 0,
                string: Some(2),
            })
        );
        let across = Address {
            track: 0,
            bar: 1,
            voice: 0,
            beat: 0,
            string: Some(2),
        };
        assert_eq!(
            tie_source(&bars, across),
            Some(Address {
                track: 0,
                bar: 0,
                voice: 0,
                beat: 2,
                string: Some(2),
            })
        );
        let different_fret = Address {
            track: 0,
            bar: 0,
            voice: 0,
            beat: 2,
            string: Some(2),
        };
        assert_eq!(tie_source(&bars, different_fret), None);
        let other_string = Address {
            string: Some(3),
            ..across
        };
        assert_eq!(tie_source(&bars, other_string), None);
        let first = Address {
            bar: 0,
            beat: 0,
            ..across
        };
        assert_eq!(tie_source(&bars, first), None);
        assert_eq!(
            tie_source(
                &bars,
                Address {
                    string: None,
                    ..across
                }
            ),
            None
        );
        let muted_bars = vec![Bar {
            voices: vec![Voice {
                beats: vec![single_note(
                    Beat {
                        duration: quarter,
                        content: BeatContent::Rest,
                        marks: Default::default(),
                    },
                    2,
                    Fret::Muted,
                )],
            }],
        }];
        assert_eq!(
            tie_source(
                &muted_bars,
                Address {
                    track: 0,
                    bar: 0,
                    voice: 0,
                    beat: 0,
                    string: Some(2),
                }
            ),
            None
        );
    }
}
