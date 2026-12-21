//! The magnetic pickup: its resonance and its slight curve.

use super::filter::Biquad;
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
    pub fn process(&mut self, x: f64) -> f64 {
        let y = self.filters[0].process(x);
        let y = self.filters[1].process(y);
        y + v::PICKUP_CURVE * y * y.abs().min(2.0)
    }

    pub fn flush(&mut self) {
        self.filters.iter_mut().for_each(Biquad::flush);
    }

    pub fn clear(&mut self) {
        self.filters.iter_mut().for_each(Biquad::clear);
    }
}
