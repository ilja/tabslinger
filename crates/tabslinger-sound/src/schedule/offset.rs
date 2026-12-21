//! How far a sounding string is pulled from its fretted pitch over time: bends, the whammy bar
//! and vibrato, each a chain of straight lines, summed.

use std::f64::consts::TAU;

use tabslinger_core::CurvePoint;

use crate::EventKind;
use crate::feel::{
    VIBRATO_DELAY_S, VIBRATO_DELAY_SHARE, VIBRATO_FADE_S, VIBRATO_HZ, VIBRATO_STEPS,
};
use crate::time_map::SAME_TIME_S;

/// `(seconds, semitones)` points joined by straight lines. Two points at one time are a jump.
#[derive(Clone, Debug)]
pub struct Line(Vec<(f64, f64)>);

impl Line {
    /// A bend or whammy curve drawn over a note from `start` to `end`.
    pub fn of_curve(points: &[CurvePoint], start: f64, end: f64) -> Self {
        let end = end.max(start);
        Self(
            points
                .iter()
                .map(|point| {
                    let at = start + (end - start) * f64::from(point.time) / 12.0;
                    (at, f64::from(point.quarter_tones) / 2.0)
                })
                .collect(),
        )
    }

    /// A straight line from no pull to `semitones`.
    pub fn rise(semitones: f64, start: f64, end: f64) -> Self {
        Self(vec![(start, 0.0), (end.max(start), semitones)])
    }

    /// The same line `semitones` higher.
    pub fn raised(mut self, semitones: f64) -> Self {
        self.0.iter_mut().for_each(|point| point.1 += semitones);
        self
    }

    /// A vibrato of a note from `start` to `end`: it pushes up from the note to `depth`
    /// semitones, starting a little late and growing.
    pub fn vibrato(depth: f64, start: f64, end: f64) -> Self {
        let onset = start + VIBRATO_DELAY_S.min((end - start) * VIBRATO_DELAY_SHARE);
        let step = 1.0 / VIBRATO_HZ / VIBRATO_STEPS;
        let steps = ((end - onset) / step).ceil().max(0.0) as usize;
        let points = (0..=steps).map(|index| {
            let at = (onset + step * index as f64).min(end);
            let grown = ((at - onset) / VIBRATO_FADE_S).min(1.0);
            let swing = 0.5 * (1.0 - (TAU * VIBRATO_HZ * (at - onset)).cos());
            (at, depth * grown * swing)
        });
        Self(points.collect())
    }

    fn start(&self) -> f64 {
        self.0[0].0
    }

    fn end(&self) -> f64 {
        self.0[self.0.len() - 1].0
    }

    /// The value at `at`, holding the first and last value outside the line.
    fn at(&self, at: f64) -> f64 {
        let next = self.0.partition_point(|point| point.0 <= at);
        match (next.checked_sub(1), self.0.get(next)) {
            (None, _) => self.0[0].1,
            (Some(before), None) => self.0[before].1,
            (Some(before), Some(&(to, high))) => {
                let (from, low) = self.0[before];
                low + (high - low) * (at - from) / (to - from)
            }
        }
    }

    /// The value at `at`, and nothing outside the line.
    fn within(&self, at: f64) -> f64 {
        if (self.start()..self.end()).contains(&at) {
            self.at(at)
        } else {
            0.0
        }
    }
}

/// Everything that pulls one tone.
#[derive(Clone, Debug, Default)]
pub struct Offsets {
    /// The note's own bends; a later one takes over from the earlier, and the last value holds.
    pub bends: Vec<Line>,
    /// Vibrato and whammy, each pulling only while it lasts.
    pub added: Vec<Line>,
}

impl Offsets {
    /// The pull at `at`, of the bends and the lines `added`.
    fn at(&self, added: &[&Line], at: f64) -> f64 {
        // Bends are added as time goes, so their starts are in order.
        let begun = self
            .bends
            .partition_point(|line| line.start() <= at + SAME_TIME_S);
        let bend = begun
            .checked_sub(1)
            .map_or(0.0, |last| self.bends[last].at(at));
        bend + added.iter().map(|line| line.within(at)).sum::<f64>()
    }

    /// The bend events from `start` to `end`, as `(at, kind)`.
    pub fn events(&self, start: f64, end: f64) -> Vec<(f64, EventKind)> {
        let mut times: Vec<f64> = self
            .bends
            .iter()
            .chain(&self.added)
            .flat_map(|line| line.0.iter().map(|point| point.0))
            .filter(|&at| at > start && at < end)
            .chain([start, end])
            .collect();
        times.sort_by(f64::total_cmp);
        times.dedup_by(|later, earlier| *later - *earlier < 1e-6);

        let mut waiting: Vec<&Line> = self.added.iter().collect();
        waiting.sort_by(|a, b| a.start().total_cmp(&b.start()));
        let mut waiting = waiting.into_iter().peekable();
        // The added lines that pull somewhere in the part at hand.
        let mut running: Vec<&Line> = Vec::new();

        let mut events = Vec::new();
        let mut current = 0.0;
        for pair in times.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            // Each part is straight, so two points inside give its ends without touching the
            // jumps at them.
            let quarter = (to - from) / 4.0;
            running.extend(std::iter::from_fn(|| {
                waiting.next_if(|line| line.start() < to)
            }));
            running.retain(|line| line.end() > from);
            let early = self.at(&running, from + quarter);
            let late = self.at(&running, to - quarter);
            let first = rounded(1.5 * early - 0.5 * late);
            let last = rounded(1.5 * late - 0.5 * early);
            if first != current {
                let semitones = first;
                events.push((
                    from,
                    EventKind::Bend {
                        semitones,
                        over: 0.0,
                    },
                ));
            }
            if last != first {
                let (semitones, over) = (last, to - from);
                events.push((from, EventKind::Bend { semitones, over }));
            }
            current = last;
        }
        events
    }
}

/// Without the noise of float arithmetic, and without a negative zero.
fn rounded(semitones: f64) -> f64 {
    (semitones * 1e6).round() / 1e6 + 0.0
}
