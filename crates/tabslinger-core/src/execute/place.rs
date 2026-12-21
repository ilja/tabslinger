//! Placing beats on the timeline: overlaps, gap rests and barline splits.

use super::{Applied, Replaced};
use crate::{
    Bar, Beat, BeatContent, BeatPosition, CommandError, Duration, Fraction, MasterBar, Note, Song,
    Voice, fill_durations,
};

#[derive(Clone, Copy)]
pub(super) struct PieceLocation {
    bar: usize,
    start: Fraction,
    duration: Duration,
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
        return Ok(vec![PieceLocation {
            bar,
            start: pos,
            duration,
        }]);
    }
    let mut pieces = Vec::new();
    let mut cursor = pos;
    for piece_duration in fill_durations(pos, meter - pos) {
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
        for piece_duration in fill_durations(Fraction::ZERO, chunk) {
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

struct Placement<'a> {
    song: &'a mut Song,
    track: usize,
    voice: usize,
    track_number: u32,
    voice_number: u32,
    applied: Applied,
}

impl Placement<'_> {
    fn place(
        &mut self,
        bar_index: usize,
        start: Fraction,
        duration: Duration,
        content: BeatContent,
    ) {
        let bar = &mut self.song.tracks[self.track].bars[bar_index];
        ensure_voice(bar, self.voice);
        let voice = &mut bar.voices[self.voice];
        let total = voice.length();
        if start > total {
            for gap in fill_durations(total, start - total) {
                voice.beats.push(Beat {
                    duration: gap,
                    content: BeatContent::Rest,
                });
            }
        }
        let end = start + duration.length();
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
        let new_beat = Beat { duration, content };
        if overlap.is_empty() {
            voice.beats.push(new_beat);
        } else {
            let first = overlap[0];
            let last = *overlap.last().expect("overlap is non-empty");
            let left: Vec<Beat> = fill_durations(starts[first], start - starts[first])
                .into_iter()
                .map(|gap| Beat {
                    duration: gap,
                    content: BeatContent::Rest,
                })
                .collect();
            let right: Vec<Beat> = fill_durations(end, ends[last] - end)
                .into_iter()
                .map(|gap| Beat {
                    duration: gap,
                    content: BeatContent::Rest,
                })
                .collect();
            for &index in &overlap {
                self.applied.replaced.push(Replaced::Beat {
                    at: position(
                        self.track_number,
                        bar_index,
                        self.voice_number,
                        starts[index],
                    ),
                    beat: voice.beats[index].clone(),
                });
            }
            let mut replacement = Vec::with_capacity(left.len() + 1 + right.len());
            replacement.extend(left);
            replacement.push(new_beat);
            replacement.extend(right);
            voice.beats.splice(first..=last, replacement);
        }
        self.applied.created.push(position(
            self.track_number,
            bar_index,
            self.voice_number,
            start,
        ));
    }
}

pub(super) fn apply_pieces(
    song: &mut Song,
    track: usize,
    voice: usize,
    track_number: u32,
    voice_number: u32,
    pieces: &[PieceLocation],
    content: &BeatContent,
) -> Applied {
    let mut placement = Placement {
        song,
        track,
        voice,
        track_number,
        voice_number,
        applied: Applied::default(),
    };
    for (index, piece) in pieces.iter().enumerate() {
        let piece_content = if index == 0 {
            content.clone()
        } else {
            tied_content(content)
        };
        placement.place(piece.bar, piece.start, piece.duration, piece_content);
    }
    placement.applied
}

fn tied_content(content: &BeatContent) -> BeatContent {
    match content {
        BeatContent::Rest => BeatContent::Rest,
        BeatContent::Notes { first, others } => BeatContent::Notes {
            first: Note {
                tied: true,
                ..*first
            },
            others: others
                .iter()
                .map(|&note| Note { tied: true, ..note })
                .collect(),
        },
    }
}

fn position(track: u32, bar: usize, voice: u32, pos: Fraction) -> BeatPosition {
    BeatPosition {
        track,
        bar: u32::try_from(bar).expect("bar index fits u32") + 1,
        voice,
        pos,
    }
}
