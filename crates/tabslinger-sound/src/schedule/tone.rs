//! What one string does from a pick until it is let go.

use tabslinger_core::{Note, SlideOut, Strum, Trill, TrillSpeed, Vibrato};

use super::offset::{Line, Offsets};
use super::strokes::Stroke;
use crate::feel::{
    SLIDE_MAX_SHARE, SLIDE_OUT_FRETS, SLIDE_OUT_S, TRILL_SCALE, VIBRATO_SLIGHT, VIBRATO_WIDE,
};
use crate::time_map::SAME_TIME_S;
use crate::{EventKind, Pick};

/// What one string does from a pick until it is let go.
pub struct Tone {
    /// 0 to 5.
    pub string: usize,
    pub voice: usize,
    /// The time of the pick.
    pub start: f64,
    pub end: f64,
    pub pick: Pick,
    /// Hammers, slides and palm changes, with their times.
    pub changes: Vec<(f64, EventKind)>,
    /// The pitch of the last hammer in `changes`.
    pub hammered: Option<f64>,
    pub offsets: Offsets,
    /// The fretted pitch now.
    pub fretted: f64,
    /// Semitones a grace bend pushed the string above it, for good.
    pub raised: f64,
    /// The fret now, for the room a slide has below.
    pub fret: u8,
    pub mute: f64,
    /// The vibrato running now: from, to and depth.
    pub vibrato: Option<(f64, f64, f64)>,
    pub slide_out: Option<SlideOut>,
    /// The pick is dragged along the string instead: down or up.
    pub scrape: Option<Strum>,
}

impl Tone {
    /// True when a hammer or a slide reaches another note at `at` or later.
    pub fn plays_on_past(&self, at: f64) -> bool {
        self.changes.iter().any(|&(start, kind)| match kind {
            EventKind::Hammer { .. } => start >= at - SAME_TIME_S,
            EventKind::Slide { over, .. } => start + over >= at - SAME_TIME_S,
            _ => false,
        })
    }

    /// End the running vibrato and slide out of the note.
    pub fn finish(&mut self) {
        self.close_vibrato();
        let frets = match self.slide_out {
            Some(SlideOut::Down) => -f64::from(SLIDE_OUT_FRETS.min(self.fret)),
            Some(SlideOut::Up) => f64::from(SLIDE_OUT_FRETS),
            _ => return,
        };
        if frets != 0.0 {
            self.slide(self.fretted + frets, SLIDE_OUT_S, self.end);
        }
    }

    /// Glide to `pitch`, arriving at `arrival`.
    pub fn slide(&mut self, pitch: f64, seconds: f64, arrival: f64) {
        let over = seconds.min((arrival - self.start).max(0.0) * SLIDE_MAX_SHARE);
        self.changes
            .push((arrival - over, EventKind::Slide { pitch, over }));
    }

    fn close_vibrato(&mut self) {
        if let Some((from, to, depth)) = self.vibrato.take() {
            self.offsets.added.push(Line::vibrato(depth, from, to));
        }
    }

    /// Carry the vibrato of `note` over `from .. to`, one vibrato across tied notes.
    pub fn shake(&mut self, note: Note, from: f64, to: f64) {
        let depth = note.marks.vibrato.map(|vibrato| match vibrato {
            Vibrato::Slight => VIBRATO_SLIGHT,
            Vibrato::Wide => VIBRATO_WIDE,
        });
        match (&mut self.vibrato, depth) {
            (Some((_, end, running)), Some(depth)) if *running == depth => *end = to,
            _ => {
                self.close_vibrato();
                self.vibrato = depth.map(|depth| (from, to, depth));
            }
        }
    }

    pub fn hammer(&mut self, at: f64, pitch: f64, velocity: f64) {
        self.hammered = Some(pitch);
        self.changes
            .push((at, EventKind::Hammer { pitch, velocity }));
    }

    /// Put the finger back on the written note when a trill left it on the other fret.
    pub fn end_trill(&mut self, at: f64, velocity: f64) {
        if self.hammered.is_some_and(|pitch| pitch != self.fretted) {
            self.hammer(at, self.fretted, velocity * TRILL_SCALE);
        }
    }

    /// Hammer between the note and the trill's fret for as long as the stroke lasts.
    pub fn trill(&mut self, trill: Trill, open: f64, stroke: &Stroke, whole: f64, velocity: f64) {
        let parts = match trill.speed {
            TrillSpeed::Sixteenth => 16.0,
            TrillSpeed::ThirtySecond => 32.0,
            TrillSpeed::SixtyFourth => 64.0,
        };
        let step = whole / parts;
        let other = open + f64::from(trill.fret.get());
        let count = ((stroke.end - stroke.start) / step).round() as usize;
        for index in 1..count {
            let pitch = if index % 2 == 1 { other } else { self.fretted };
            let at = stroke.start + step * index as f64;
            self.hammer(at, pitch, velocity * TRILL_SCALE);
        }
    }
}
