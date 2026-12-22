//! The beats of each voice in playing order, with their times in seconds. Grace notes are
//! strikes of their own, with the time they take from a neighbour.

use tabslinger_core::{
    BeatContent, BeatMarks, Fraction, Fret, GraceLength, GraceTransition, Note, NoteMarks,
    SlideOut, Song,
};

use super::loudness::Loudness;
use crate::TimeMap;
use crate::feel::{GRACE_MAX_SHARE, GRACE_SCALE};
use crate::time_map::SAME_TIME_S;

/// Something one voice does at one time: a beat, a rest or a grace note.
pub struct Strike<'song> {
    pub played: usize,
    /// The written position of its beat in the bar.
    pub pos: Fraction,
    pub grace: bool,
    pub start: f64,
    /// When its time is up.
    pub end: f64,
    /// Seconds of a whole note here.
    pub whole: f64,
    /// How much longer than written it lasts; swing makes this other than 1.
    pub stretch: f64,
    /// Empty for a rest.
    pub notes: Vec<Note>,
    pub marks: &'song BeatMarks,
    /// How the notes of a grace strike lead on; a beat's notes say it in their marks.
    pub grace_lead: Option<GraceTransition>,
    /// The velocity of a plain note.
    pub velocity: f64,
}

impl Strike<'_> {
    /// How `note` leads into the next note on its string.
    pub fn lead(&self, note: Note) -> Option<Lead> {
        match self.grace_lead {
            Some(GraceTransition::Legato) => return Some(Lead::Hammer),
            Some(GraceTransition::Slide) => return Some(Lead::LegatoSlide),
            Some(GraceTransition::Bend) => return Some(Lead::Bend),
            None => {}
        }
        match note.marks {
            NoteMarks { legato: true, .. } => Some(Lead::Hammer),
            NoteMarks {
                slide_out: Some(SlideOut::Shift),
                ..
            } => Some(Lead::ShiftSlide),
            NoteMarks {
                slide_out: Some(SlideOut::Legato),
                ..
            } => Some(Lead::LegatoSlide),
            _ => None,
        }
    }
}

/// How a note connects into the next one on its string.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Lead {
    Hammer,
    ShiftSlide,
    LegatoSlide,
    Bend,
}

/// The strikes of track `track` that start within `span`, voice by voice.
pub fn strikes<'song>(
    song: &'song Song,
    track: usize,
    map: &TimeMap,
    span: (f64, f64),
) -> Vec<Vec<Strike<'song>>> {
    let track = &song.tracks[track];
    let loudness = Loudness::of(track);
    let voices = track
        .bars
        .iter()
        .map(|bar| bar.voices.len())
        .max()
        .unwrap_or(0);
    (0..voices)
        .map(|voice| {
            let mut strikes: Vec<Strike> = Vec::new();
            for (played, bar) in map.played().iter().enumerate() {
                let Some(data) = track.bars[bar.bar].voices.get(voice) else {
                    continue;
                };
                let times = map.voice_times(played, data);
                let mut pos = Fraction::ZERO;
                for beat in &data.beats {
                    // The span names written places, so the bar's time decides what is in it.
                    let in_bar = map.seconds(played, pos);
                    let written = pos;
                    pos = pos + beat.duration.length();
                    if in_bar < span.0 - SAME_TIME_S || in_bar >= span.1 - SAME_TIME_S {
                        continue;
                    }
                    let strike = Strike {
                        played,
                        pos: written,
                        grace: false,
                        start: times.seconds(written),
                        end: times.seconds(pos).min(span.1),
                        whole: map.whole_seconds(played),
                        stretch: times.stretch(written, pos),
                        notes: match beat.content {
                            BeatContent::Rest => Vec::new(),
                            BeatContent::Notes { .. } => beat.content.notes().collect(),
                        },
                        marks: &beat.marks,
                        grace_lead: None,
                        velocity: loudness.velocity(bar.bar, written),
                    };
                    push_with_grace(&mut strikes, strike);
                }
            }
            strikes
        })
        .collect()
}

static NO_MARKS: std::sync::LazyLock<BeatMarks> = std::sync::LazyLock::new(BeatMarks::default);

/// Add `strike` after its grace notes. Grace notes before the beat shorten the strike before
/// them; on the beat, or with nothing before, they delay the beat.
fn push_with_grace<'song>(strikes: &mut Vec<Strike<'song>>, mut strike: Strike<'song>) {
    let marks = strike.marks;
    if marks.grace.is_empty() {
        strikes.push(strike);
        return;
    }
    let lengths: Vec<f64> = marks
        .grace
        .iter()
        .map(|grace| {
            let parts = match grace.length {
                GraceLength::Sixteenth => 16.0,
                GraceLength::ThirtySecond => 32.0,
                GraceLength::SixtyFourth => 64.0,
            };
            strike.whole / parts
        })
        .collect();
    let wanted: f64 = lengths.iter().sum();
    let before = strikes
        .last_mut()
        .filter(|before| !marks.grace_on_beat && before.end >= strike.start - SAME_TIME_S);
    let (mut at, taken) = match before {
        Some(before) => {
            let taken = wanted.min((before.end - before.start) * GRACE_MAX_SHARE);
            before.end = strike.start - taken;
            (before.end, taken)
        }
        None => {
            let taken = wanted.min((strike.end - strike.start) * GRACE_MAX_SHARE);
            let at = strike.start;
            strike.start += taken;
            (at, taken)
        }
    };
    let muted = strike.notes.iter().any(|note| note.marks.palm_mute);
    for (grace, length) in marks.grace.iter().zip(lengths) {
        let length = length * taken / wanted;
        let mut note = Note::new(grace.string.get(), grace.fret);
        note.marks.palm_mute = muted && grace.fret != Fret::Muted;
        strikes.push(Strike {
            grace: true,
            start: at,
            end: at + length,
            notes: vec![note],
            marks: &NO_MARKS,
            grace_lead: grace.transition,
            velocity: strike.velocity * GRACE_SCALE,
            ..strike
        });
        at += length;
    }
    strikes.push(strike);
}
