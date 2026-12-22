//! Placing beats on the timeline: overlaps, gap rests and barline splits.

use super::passage::{join_staff_signs, marks_after, marks_before};
use super::{Applied, Replaced};
use crate::{
    Bar, Beat, BeatContent, BeatPosition, CommandError, Duration, Fraction, MasterBar, Note, Song,
    Voice, gap_durations,
};

#[derive(Clone, Copy)]
pub(super) struct PieceLocation {
    pub(super) bar: usize,
    pub(super) start: Fraction,
    duration: Duration,
}

impl PieceLocation {
    /// A beat written as one piece where it is.
    pub(super) fn whole(bar: usize, start: Fraction, duration: Duration) -> Self {
        Self {
            bar,
            start,
            duration,
        }
    }
}

pub(super) fn plan_pieces(
    bars: &[MasterBar],
    bar: usize,
    pos: Fraction,
    duration: Duration,
) -> Result<Vec<PieceLocation>, CommandError> {
    let meter = bars[bar].meter.length();
    let length = duration.length();
    if pos + length <= meter {
        return Ok(vec![PieceLocation::whole(bar, pos, duration)]);
    }
    // What crosses the barline is written in plain values, else in the beat's own tuplets.
    let gaps = |start, span| gap_durations(start, span, None, Some(duration));
    let mut pieces = Vec::new();
    let mut cursor = pos;
    for piece_duration in gaps(pos, meter - pos) {
        pieces.push(PieceLocation {
            bar,
            start: cursor,
            duration: piece_duration,
        });
        cursor = cursor + piece_duration.length();
    }
    let mut tail = pos + length - meter;
    let mut next_bar = bar + 1;
    while tail > Fraction::ZERO {
        let Some(next) = bars.get(next_bar) else {
            return Err(CommandError::NoNextBar {
                bar: u32::try_from(next_bar).expect("bar index fits u32"),
            });
        };
        let next_meter = next.meter.length();
        let chunk = if tail <= next_meter { tail } else { next_meter };
        let mut cursor = Fraction::ZERO;
        for piece_duration in gaps(Fraction::ZERO, chunk) {
            pieces.push(PieceLocation {
                bar: next_bar,
                start: cursor,
                duration: piece_duration,
            });
            cursor = cursor + piece_duration.length();
        }
        if tail <= next_meter {
            break;
        }
        tail = tail - next_meter;
        next_bar += 1;
    }
    Ok(pieces)
}

fn ensure_voice(bar: &mut Bar, voice: usize) {
    while bar.voices.len() <= voice {
        bar.voices.push(Voice { beats: Vec::new() });
    }
}

/// The beats to write for `beat` split into `pieces`: the first keeps what belongs to the
/// start of the beat, the later ones are tied to it, and the last one leads to the next note.
pub(super) fn split_beat(
    beat: &Beat,
    pieces: Vec<PieceLocation>,
) -> impl Iterator<Item = (PieceLocation, Beat)> + '_ {
    let last = pieces.len().saturating_sub(1);
    pieces.into_iter().enumerate().map(move |(index, piece)| {
        let mut part = if index == 0 {
            beat.clone()
        } else {
            tied_beat(beat)
        };
        if last > 0 {
            place_leading_marks(&mut part, beat, index == last);
        }
        part.duration = piece.duration;
        (piece, part)
    })
}

/// Writes beats into one voice of a track, over whatever is there.
pub(super) struct Placement<'a> {
    song: &'a mut Song,
    track: usize,
    voice: usize,
    at: BeatPosition,
    applied: Applied,
}

impl<'a> Placement<'a> {
    /// `at` gives the track and voice numbers the replies name.
    pub(super) fn new(song: &'a mut Song, track: usize, voice: usize, at: BeatPosition) -> Self {
        Self {
            song,
            track,
            voice,
            at,
            applied: Applied::default(),
        }
    }

    pub(super) fn into_applied(self) -> Applied {
        self.applied
    }

    /// Write `beats`, one after the other from `start` in bar `bar_index`, as one span: what
    /// they cover is replaced once, so no beat of the span overwrites another.
    pub(super) fn place(&mut self, bar_index: usize, start: Fraction, beats: Vec<Beat>) {
        let (Some(first_new), Some(last_new)) = (beats.first(), beats.last()) else {
            return;
        };
        let (before_first, after_last) = (first_new.duration, last_new.duration);
        let at = |pos| position(self.at.track, bar_index, self.at.voice, pos);
        let bar = &mut self.song.tracks[self.track].bars[bar_index];
        ensure_voice(bar, self.voice);
        let voice = &mut bar.voices[self.voice];
        let rests = |start, span, inside, beside| {
            gap_durations(start, span, inside, Some(beside))
                .into_iter()
                .map(Beat::rest)
        };
        let total = voice.length();
        if start > total {
            voice
                .beats
                .extend(rests(total, start - total, None, before_first));
        }
        let mut end = start;
        for beat in &beats {
            self.applied.created.push(at(end));
            end = end + beat.duration.length();
        }
        let starts = voice.starts();
        let overlap: Vec<usize> = (0..voice.beats.len())
            .filter(|&index| {
                starts[index] < end && starts[index] + voice.beats[index].duration.length() > start
            })
            .collect();
        if let (Some(&first), Some(&last)) = (overlap.first(), overlap.last()) {
            let last_end = starts[last] + voice.beats[last].duration.length();
            let left = rests(
                starts[first],
                start - starts[first],
                Some(voice.beats[first].duration),
                before_first,
            );
            let right = rests(
                end,
                last_end - end,
                Some(voice.beats[last].duration),
                after_last,
            );
            let mut replacement: Vec<Beat> = left.chain(beats).chain(right).collect();
            keep_staff_signs(&mut replacement, voice, &starts, starts[first]);
            for &index in &overlap {
                self.applied.replaced.push(Replaced::Beat {
                    at: at(starts[index]),
                    beat: voice.beats[index].clone(),
                });
            }
            voice.beats.splice(first..=last, replacement);
        } else {
            voice.beats.extend(beats);
        }
        self.join_past(bar_index, total);
    }

    /// The beats from `end`, where the voice stopped before, belong to a passage that runs on
    /// from the beat before them into the next bar.
    fn join_past(&mut self, bar_index: usize, end: Fraction) {
        let bars = &self.song.tracks[self.track].bars;
        let voice = &bars[bar_index].voices[self.voice];
        let starts = voice.starts();
        let Some(from) = starts.iter().position(|&start| start >= end) else {
            return;
        };
        let before = match from.checked_sub(1) {
            Some(index) => Some(voice.beats[index].marks.clone()),
            None => marks_before(bars, bar_index, self.voice),
        };
        let after = marks_after(bars, bar_index, self.voice);
        let voice = &mut self.song.tracks[self.track].bars[bar_index].voices[self.voice];
        join_staff_signs(&mut voice.beats[from..], before.as_ref(), after.as_ref());
    }

    /// Write pieces that follow each other, bar by bar.
    pub(super) fn place_pieces(&mut self, pieces: Vec<(PieceLocation, Beat)>) {
        for run in pieces.chunk_by(|a, b| a.0.bar == b.0.bar) {
            let (first, _) = &run[0];
            let beats = run.iter().map(|(_, beat)| beat.clone()).collect();
            self.place(first.bar, first.start, beats);
        }
    }
}

/// Give each new beat the barre and octave sign of the beat that held its start before, so
/// that halving or retyping a beat leaves no hole in a marked passage.
fn keep_staff_signs(new: &mut [Beat], voice: &Voice, starts: &[Fraction], from: Fraction) {
    let mut pos = from;
    for beat in new {
        let over = starts.iter().rposition(|&start| start <= pos);
        if let Some(old) = over.map(|index| &voice.beats[index])
            && pos < starts[over.unwrap_or(0)] + old.duration.length()
        {
            beat.marks.take_staff_signs(&old.marks);
            // A later piece of the beat goes on with its swell.
            if pos > starts[over.unwrap_or(0)] {
                beat.marks.swell_joined = beat.marks.swell.is_some();
            }
        }
        pos = pos + beat.duration.length();
    }
}

/// Write `beat` over `pieces`; `at` is where the command wrote it.
pub(super) fn apply_pieces(
    song: &mut Song,
    track: usize,
    voice: usize,
    at: BeatPosition,
    pieces: Vec<PieceLocation>,
    beat: &Beat,
) -> Applied {
    let mut placement = Placement::new(song, track, voice, at);
    placement.place_pieces(split_beat(beat, pieces).collect());
    placement.into_applied()
}

fn tied_beat(beat: &Beat) -> Beat {
    let content = match &beat.content {
        BeatContent::Rest => BeatContent::Rest,
        BeatContent::Notes { first, others } => BeatContent::Notes {
            first: tied_note(*first),
            others: others.iter().map(|&note| tied_note(note)).collect(),
        },
    };
    Beat {
        duration: beat.duration,
        content,
        marks: beat.marks.sustained(),
    }
}

/// Give the marks that lead to the next note to the last piece only.
fn place_leading_marks(part: &mut Beat, whole: &Beat, is_last: bool) {
    let BeatContent::Notes { first, others } = &mut part.content else {
        return;
    };
    for (note, source) in std::iter::once(first)
        .chain(others)
        .zip(whole.content.notes())
    {
        note.marks.legato = is_last && source.marks.legato;
        note.marks.slide_out = source.marks.slide_out.filter(|_| is_last);
    }
}

/// A later piece of a split note.
fn tied_note(note: Note) -> Note {
    Note {
        tied: true,
        marks: note.marks.sustained(),
        ..note
    }
}

pub(super) fn position(track: u32, bar: usize, voice: u32, pos: Fraction) -> BeatPosition {
    BeatPosition {
        track,
        bar: u32::try_from(bar).expect("bar index fits u32") + 1,
        voice,
        pos,
    }
}
