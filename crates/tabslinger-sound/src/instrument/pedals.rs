//! What sits between the pickup of the guitar and the amp: the volume knob and the wah pedal,
//! moved by the track's points.

use super::filter::Svf;
use super::rate::Rate;
use super::voicing as v;
use crate::events::{ControlPoint, TrackEvents};

/// A control's points on the internal sample grid.
#[derive(Default)]
struct Points(Vec<(u64, Option<f64>)>);

impl Points {
    fn of(points: &[ControlPoint], rate: f64) -> Self {
        let mut points: Vec<(u64, Option<f64>)> = points
            .iter()
            .map(|point| {
                let at = if point.at.is_finite() {
                    (point.at.clamp(0.0, 1e7) * rate).round() as u64
                } else {
                    0
                };
                let value = point.value.filter(|value| value.is_finite());
                (at, value.map(|value| value.clamp(0.0, 1.0)))
            })
            .collect();
        points.sort_by_key(|point| point.0);
        Self(points)
    }

    /// The value at `clock`: a straight line between two points that have one. None before the
    /// first.
    fn at(&self, clock: u64) -> Option<f64> {
        let next = self.0.partition_point(|point| point.0 <= clock);
        let (from, value) = *self.0.get(next.checked_sub(1)?)?;
        match (value, self.0.get(next)) {
            (Some(value), Some(&(to, Some(target)))) => {
                let share = (clock - from) as f64 / (to - from) as f64;
                Some(value + (target - value) * share)
            }
            _ => value,
        }
    }
}

/// Where a control stands at the start and at the end of a control period.
#[derive(Clone, Copy)]
struct Travel {
    from: f64,
    to: f64,
}

impl Travel {
    fn resting(at: f64) -> Self {
        Self { from: at, to: at }
    }

    fn head_for(&mut self, target: f64, most: f64) {
        self.from = self.to;
        self.to += (target - self.to).clamp(-most, most);
    }

    fn at(self, share: f64) -> f64 {
        self.from + (self.to - self.from) * share
    }
}

pub(super) struct Pedals {
    volume: Points,
    wah: Points,
    /// Where the knob and the pedal stand, and how much of the wah is heard.
    knob: Travel,
    pedal: Travel,
    mix: Travel,
    band: Svf,
    /// The highs the pedal takes above its peak: the state and the share per sample.
    top: f64,
    top_share: f64,
    /// The most each moves in one control period.
    knob_step: f64,
    pedal_step: f64,
    mix_step: f64,
    rate: f64,
}

impl Pedals {
    pub fn new(rate: &Rate) -> Self {
        let step = |seconds: f64| v::CONTROL_PERIOD as f64 / (seconds * rate.internal);
        Self {
            volume: Points::default(),
            wah: Points::default(),
            knob: Travel::resting(1.0),
            pedal: Travel::resting(0.0),
            mix: Travel::resting(0.0),
            band: Svf::default(),
            top: 0.0,
            top_share: 1.0,
            knob_step: step(v::KNOB_TRAVEL),
            pedal_step: step(v::PEDAL_TRAVEL),
            mix_step: step(v::WAH_SWITCH),
            rate: rate.internal,
        }
    }

    /// Takes the points of a track. Allocates.
    pub fn load(&mut self, events: &TrackEvents) {
        self.volume = Points::of(&events.volume, self.rate);
        self.wah = Points::of(&events.wah, self.rate);
    }

    /// Exchanges the points with `other`; the knob and the pedal stay where they are and move
    /// on from there. Never allocates.
    pub fn swap_points(&mut self, other: &mut Self) {
        std::mem::swap(&mut self.volume, &mut other.volume);
        std::mem::swap(&mut self.wah, &mut other.wah);
    }

    /// Stands as written at `clock` at once, for a guitar that is not heard.
    pub fn set(&mut self, clock: u64) {
        self.knob = Travel::resting(self.volume.at(clock).unwrap_or(1.0));
        let pedal = self.wah.at(clock);
        self.pedal = Travel::resting(pedal.unwrap_or(self.pedal.to));
        self.mix = Travel::resting(f64::from(u8::from(pedal.is_some())));
        self.band.clear();
        self.top = 0.0;
        if pedal.is_some() {
            self.tune();
        }
    }

    /// Moves on for the control period that starts at `clock`.
    pub fn advance(&mut self, clock: u64) {
        if self.unused() {
            return;
        }
        let end = clock + v::CONTROL_PERIOD;
        let knob = self.volume.at(end).unwrap_or(1.0);
        self.knob.head_for(knob, self.knob_step);
        let written = self.wah.at(end);
        if let Some(pedal) = written {
            if self.mix.to == 0.0 {
                // It starts where it is written, not where it was left.
                self.pedal = Travel::resting(pedal);
                self.band.clear();
                self.top = 0.0;
            } else {
                self.pedal.head_for(pedal, self.pedal_step);
            }
        }
        let heard = f64::from(u8::from(written.is_some()));
        self.mix.head_for(heard, self.mix_step);
        if self.wah_heard() {
            self.tune();
            self.band.flush();
        }
    }

    /// True when nothing is marked and the knob and the pedal are back where they rest.
    fn unused(&self) -> bool {
        self.volume.0.is_empty()
            && self.wah.0.is_empty()
            && self.knob.from == 1.0
            && self.knob.to == 1.0
            && !self.wah_heard()
    }

    fn wah_heard(&self) -> bool {
        self.mix.from > 0.0 || self.mix.to > 0.0
    }

    fn tune(&mut self) {
        let frequency = v::WAH_HEEL * (v::WAH_TOE / v::WAH_HEEL).powf(self.pedal.to);
        self.band.tune(frequency, v::WAH_Q, self.rate);
        let cutoff = std::f64::consts::TAU * frequency * v::WAH_TOP;
        self.top_share = 1.0 - (-cutoff / self.rate).exp();
    }

    /// Changes the strings' signal in place; `clock` is that of its first sample.
    #[inline]
    pub fn process(&mut self, samples: &mut [f64], clock: u64) {
        if self.unused() {
            return;
        }
        let wah = self.wah_heard();
        let period = v::CONTROL_PERIOD;
        for (at, sample) in (clock % period..).zip(samples) {
            let share = (at + 1) as f64 / period as f64;
            // The knob has an audio taper.
            let turned = self.knob.at(share);
            let x = *sample * turned * turned;
            *sample = if wah {
                let peak = self.band.peak(x) * v::WAH_GAIN + x * v::WAH_DRY;
                self.top += (peak - self.top) * self.top_share;
                let wet = self.top;
                x + (wet - x) * self.mix.at(share)
            } else {
                x
            };
        }
    }
}
