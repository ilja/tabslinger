//! A clean amp: a gentle compressor, a slightly uneven valve and an open speaker.

use super::Follower;
use crate::instrument::filter::{Biquad, cascade};
use crate::instrument::rate::Rate;

const INPUT_HIGHPASS: (f64, f64) = (70.0, 0.7);
const COMPRESSOR_RISE: f64 = 0.0006;
const COMPRESSOR_FALL: f64 = 0.000_02;
const COMPRESSION: f64 = 2.2;
const DRIVE: f64 = 1.5;
const BIAS: f64 = 0.08;
const OUTPUT: f64 = 0.9;

pub(in crate::instrument) struct CleanAmp {
    input: Biquad,
    compressor: Follower,
    cabinet: [Biquad; 6],
    /// The valve's output at rest, taken away so silence stays silent.
    rest: f64,
}

impl CleanAmp {
    pub fn new(rate: &Rate) -> Self {
        let at = rate.internal;
        Self {
            input: Biquad::highpass(INPUT_HIGHPASS, at),
            compressor: Follower::new(COMPRESSOR_RISE, COMPRESSOR_FALL, rate),
            cabinet: [
                Biquad::highpass((75.0, 0.7), at),
                Biquad::peak(130.0, 0.9, 2.0, at),
                Biquad::peak(420.0, 0.8, -3.5, at),
                Biquad::peak(2600.0, 0.7, 7.0, at),
                Biquad::lowpass((5600.0, 0.8), at),
                Biquad::lowpass((8000.0, 0.6), at),
            ],
            rest: BIAS.tanh(),
        }
    }

    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let y = self.input.process(x);
        let gain = 1.0 / (1.0 + COMPRESSION * self.compressor.follow(x.abs()));
        let y = (y * gain * DRIVE + BIAS).tanh() - self.rest;
        cascade(&mut self.cabinet, y) * OUTPUT
    }

    pub fn flush(&mut self) {
        self.input.flush();
        self.cabinet.iter_mut().for_each(Biquad::flush);
    }

    pub fn clear(&mut self) {
        self.input.clear();
        self.compressor.level = 0.0;
        self.cabinet.iter_mut().for_each(Biquad::clear);
    }
}
