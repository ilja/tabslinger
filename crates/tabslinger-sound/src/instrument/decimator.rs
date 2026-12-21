//! The lowpass before the oversampled signal is thinned to the output rate.

use super::filter::{Biquad, cascade};
use super::voicing as v;

pub(super) struct Decimator {
    sections: [Biquad; 4],
}

impl Decimator {
    pub fn new(rate: f64) -> Self {
        Self {
            sections: v::DECIMATOR_Q.map(|q| Biquad::lowpass((v::DECIMATOR_CUTOFF, q), rate)),
        }
    }

    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        cascade(&mut self.sections, x)
    }

    pub fn flush(&mut self) {
        self.sections.iter_mut().for_each(Biquad::flush);
    }

    pub fn clear(&mut self) {
        self.sections.iter_mut().for_each(Biquad::clear);
    }
}
