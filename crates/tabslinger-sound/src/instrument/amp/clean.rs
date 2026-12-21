//! A clean amp: a gentle compressor, a slightly uneven valve and an open speaker.

use super::Follower;
use crate::instrument::delay::CHUNK;
use crate::instrument::filter::{Biquad, cascade_block};
use crate::instrument::math::tanh;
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

    pub fn process(&mut self, block: &mut [f64]) {
        let mut gains = [0.0; CHUNK];
        for (gain, x) in gains.iter_mut().zip(block.iter()) {
            *gain = 1.0 / (1.0 + COMPRESSION * self.compressor.follow(x.abs()));
        }
        cascade_block::<1>(std::slice::from_mut(&mut self.input), block);
        for (y, gain) in block.iter_mut().zip(gains) {
            *y = tanh(*y * gain * DRIVE + BIAS) - self.rest;
        }
        cascade_block::<3>(&mut self.cabinet, block);
        block.iter_mut().for_each(|y| *y *= OUTPUT);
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
