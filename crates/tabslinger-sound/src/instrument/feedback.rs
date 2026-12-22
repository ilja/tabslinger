//! Feedback: the amp and the speaker drive one partial of a held string until it sings.

use std::f64::consts::{PI, TAU};

use super::rate::Rate;
use super::voicing as v;

const SILENT: f64 = 1e-4;

pub(super) struct Feedback {
    level: f64,
    phase: f64,
    swell: f64,
    fade: f64,
    step: f64,
    /// Peak level at the pickup, and what it moves to when the amp changes.
    peak: f64,
    peak_to_be: f64,
    glide: f64,
    rate: f64,
}

impl Feedback {
    pub fn new(peak: f64, rate: &Rate) -> Self {
        Self {
            level: 0.0,
            phase: 0.0,
            swell: 1.0 - rate.fall(v::FEEDBACK_SWELL),
            fade: rate.fall(v::FEEDBACK_FADE),
            step: 0.0,
            peak,
            peak_to_be: peak,
            glide: rate.smoothing(v::FEEDBACK_PEAK_GLIDE),
            rate: rate.internal,
        }
    }

    pub fn follow(&mut self, frequency: f64) {
        let partial = (frequency * v::FEEDBACK_PARTIAL).min(self.rate / 4.0);
        self.step = 2.0 * PI * partial / self.rate;
    }

    /// The amp changed: a note that sings moves to `peak`, a silent one takes it at once.
    pub fn set_peak(&mut self, peak: f64) {
        self.peak_to_be = peak;
        if !self.sounding() {
            self.peak = peak;
        }
    }

    pub fn sounding(&self) -> bool {
        self.level > 0.0
    }

    /// True when [`Feedback::step`] can only return silence.
    pub fn idle(&self, singing: bool) -> bool {
        !singing && self.level <= 0.0
    }

    /// `singing` is true while the string's note asks for feedback; `since` its age in seconds.
    #[inline]
    pub fn step(&mut self, singing: bool, since: f64) -> f64 {
        if singing && since > v::FEEDBACK_DELAY {
            self.level += (1.0 - self.level) * self.swell;
        } else if self.level > 0.0 {
            self.level *= self.fade;
            if self.level < SILENT {
                self.level = 0.0;
                self.phase = 0.0;
            }
        }
        if self.level <= 0.0 {
            return 0.0;
        }
        self.peak += (self.peak_to_be - self.peak) * self.glide;
        self.phase += self.step;
        if self.phase > TAU {
            self.phase -= TAU;
        }
        self.peak * self.level * self.phase.sin()
    }

    pub fn clear(&mut self) {
        self.level = 0.0;
        self.phase = 0.0;
        self.peak = self.peak_to_be;
    }
}
