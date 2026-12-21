//! Placing beats on the timeline: overlaps, gap rests and barline splits.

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

    pub(super) fn place(&mut self, bar_index: usize, start: Fraction, new_beat: Beat) {
        let at = |pos| position(self.at.track, bar_index, self.at.voice, pos);
        let bar = &mut self.song.tracks[self.track].bars[bar_index];
        ensure_voice(bar, self.voice);
        let voice = &mut bar.voices[self.voice];
        let beside = Some(new_beat.duration);
        let rests = |start, span, inside| {
            gap_durations(start, span, inside, beside)
                .into_iter()
                .map(Beat::rest)
        };
        let total = voice.length();
        if start > total {
            voice.beats.extend(rests(total, start - total, None));
        }
        let end = start + new_beat.duration.length();
        let starts = voice.starts();
        let ends: Vec<Fraction> = voice
            .beats
            .iter()
            .enumerate()
            .map(|(index, beat)| starts[index] + beat.duration.length())
            .collect();
        let overlap: Vec<usize> = (0..voice.beats.len())
            .filter(|&index| starts[index] < end && ends[index] > start)
            .collect();
        if let (Some(&first), Some(&last)) = (overlap.first(), overlap.last()) {
            let left = rests(
                starts[first],
                start - starts[first],
                Some(voice.beats[first].duration),
            );
            let right = rests(end, ends[last] - end, Some(voice.beats[last].duration));
            let replacement: Vec<Beat> = left.chain([new_beat]).chain(right).collect();
            for &index in &overlap {
                self.applied.replaced.push(Replaced::Beat {
                    at: at(starts[index]),
                    beat: voice.beats[index].clone(),
                });
            }
            voice.beats.splice(first..=last, replacement);
        } else {
            voice.beats.push(new_beat);
        }
        self.applied.created.push(at(start));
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
    for (piece, part) in split_beat(beat, pieces) {
        placement.place(piece.bar, piece.start, part);
    }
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
