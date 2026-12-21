//! A high gain amp: noise gate, three clipping stages and a closed speaker cabinet.

use super::Follower;
use crate::instrument::filter::{Biquad, cascade};
use crate::instrument::rate::Rate;

const ENVELOPE_RISE: f64 = 0.002;
const ENVELOPE_FALL: f64 = 0.000_06;
/// The gate closes below this input level, with the third power of what is left of it.
const GATE_THRESHOLD: f64 = 0.012;
const GATE_SPEED: f64 = 0.0008;
/// Gain and bias of the three stages.
const FIRST_STAGE: (f64, f64) = (7.0, 0.2);
const SECOND_STAGE: (f64, f64) = (3.2, -0.25);
const THIRD_GAIN: f64 = 1.6;
const OUTPUT: f64 = 0.6;

pub(in crate::instrument) struct DistortedAmp {
    input: [Biquad; 3],
    between: [Biquad; 3],
    cabinet: [Biquad; 8],
    envelope: Follower,
    gate: f64,
    gate_speed: f64,
    first_rest: f64,
    second_rest: f64,
}

impl DistortedAmp {
    pub fn new(rate: &Rate) -> Self {
        let at = rate.internal;
        Self {
            input: [
                Biquad::highpass((125.0, 0.7), at),
                Biquad::peak(850.0, 0.6, 7.0, at),
                Biquad::lowpass((7500.0, 0.7), at),
            ],
            between: [
                Biquad::highpass((60.0, 0.7), at),
                Biquad::highpass((80.0, 0.7), at),
                Biquad::lowpass((8500.0, 0.7), at),
            ],
            cabinet: [
                Biquad::highpass((78.0, 0.8), at),
                Biquad::peak(115.0, 1.1, 4.5, at),
                Biquad::peak(420.0, 0.8, -5.0, at),
                Biquad::peak(1450.0, 1.4, -2.0, at),
                Biquad::peak(2700.0, 1.1, 5.0, at),
                Biquad::peak(3900.0, 3.0, -4.0, at),
                Biquad::lowpass((4900.0, 0.9), at),
                Biquad::lowpass((5600.0, 0.6), at),
            ],
            envelope: Follower::new(ENVELOPE_RISE, ENVELOPE_FALL, rate),
            gate: 0.0,
            gate_speed: rate.smoothing(GATE_SPEED),
            first_rest: FIRST_STAGE.1.tanh(),
            second_rest: SECOND_STAGE.1.tanh(),
        }
    }

    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let level = self.envelope.follow(x.abs());
        let open = if level > GATE_THRESHOLD {
            1.0
        } else {
            (level / GATE_THRESHOLD).powi(3)
        };
        self.gate += (open - self.gate) * self.gate_speed;
        let y = cascade(&mut self.input, x) * self.gate;
        let y = (y * FIRST_STAGE.0 + FIRST_STAGE.1).tanh() - self.first_rest;
        let y = self.between[0].process(y);
        let y = (y * SECOND_STAGE.0 + SECOND_STAGE.1).tanh() - self.second_rest;
        let y = self.between[1].process(y);
        let y = self.between[2].process(y);
        let y = (y * THIRD_GAIN).tanh();
        cascade(&mut self.cabinet, y) * OUTPUT
    }

    pub fn flush(&mut self) {
        let filters = self.input.iter_mut().chain(&mut self.between);
        filters.chain(&mut self.cabinet).for_each(Biquad::flush);
        if self.gate < 1e-20 {
            self.gate = 0.0;
        }
    }

    pub fn clear(&mut self) {
        let filters = self.input.iter_mut().chain(&mut self.between);
        filters.chain(&mut self.cabinet).for_each(Biquad::clear);
        self.envelope.level = 0.0;
        self.gate = 0.0;
    }
}
