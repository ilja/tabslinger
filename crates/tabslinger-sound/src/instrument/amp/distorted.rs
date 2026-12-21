//! A high gain amp: noise gate, three clipping stages and a closed speaker cabinet.

use super::Follower;
use crate::instrument::delay::CHUNK;
use crate::instrument::filter::{Biquad, cascade_block};
use crate::instrument::math::tanh;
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

    pub fn process(&mut self, block: &mut [f64]) {
        let mut gates = [0.0; CHUNK];
        for (gate, x) in gates.iter_mut().zip(block.iter()) {
            let level = self.envelope.follow(x.abs());
            let open = if level > GATE_THRESHOLD {
                1.0
            } else {
                (level / GATE_THRESHOLD).powi(3)
            };
            self.gate += (open - self.gate) * self.gate_speed;
            *gate = self.gate;
        }
        cascade_block::<3>(&mut self.input, block);
        for (y, gate) in block.iter_mut().zip(gates) {
            *y = tanh(*y * gate * FIRST_STAGE.0 + FIRST_STAGE.1) - self.first_rest;
        }
        cascade_block::<1>(&mut self.between[..1], block);
        for y in block.iter_mut() {
            *y = tanh(*y * SECOND_STAGE.0 + SECOND_STAGE.1) - self.second_rest;
        }
        cascade_block::<2>(&mut self.between[1..], block);
        block.iter_mut().for_each(|y| *y = tanh(*y * THIRD_GAIN));
        cascade_block::<4>(&mut self.cabinet, block);
        block.iter_mut().for_each(|y| *y *= OUTPUT);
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
