//! The magnetic pickup: its resonance and its slight curve.

use super::filter::{Biquad, cascade_block};
use super::voicing as v;

pub(super) struct Pickup {
    filters: [Biquad; 2],
}

impl Pickup {
    pub fn new(lowpass: (f64, f64), rate: f64) -> Self {
        Self {
            filters: [
                Biquad::lowpass(lowpass, rate),
                Biquad::highpass(v::PICKUP_HIGHPASS, rate),
            ],
        }
    }

    #[inline]
    pub fn process(&mut self, block: &mut [f64]) {
        cascade_block::<2>(&mut self.filters, block);
        for y in block {
            *y += v::PICKUP_CURVE * *y * y.abs().min(2.0);
        }
    }

    pub fn flush(&mut self) {
        self.filters.iter_mut().for_each(Biquad::flush);
    }

    pub fn clear(&mut self) {
        self.filters.iter_mut().for_each(Biquad::clear);
    }
}
