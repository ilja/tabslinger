//! Second order filters.

use std::f64::consts::PI;

/// Filter memory below this is silence; clearing it keeps denormals away.
const SILENCE: f64 = 1e-20;

#[derive(Clone, Copy)]
pub(super) struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}

impl Biquad {
    fn normalised(b: [f64; 3], a: [f64; 3]) -> Self {
        Self {
            b: b.map(|b| b / a[0]),
            a: [a[1] / a[0], a[2] / a[0]],
            z: [0.0; 2],
        }
    }

    pub fn lowpass((frequency, q): (f64, f64), rate: f64) -> Self {
        let (sin, cos) = (2.0 * PI * frequency / rate).sin_cos();
        let alpha = sin / 2.0 / q;
        Self::normalised(
            [(1.0 - cos) / 2.0, 1.0 - cos, (1.0 - cos) / 2.0],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        )
    }

    pub fn highpass((frequency, q): (f64, f64), rate: f64) -> Self {
        let (sin, cos) = (2.0 * PI * frequency / rate).sin_cos();
        let alpha = sin / 2.0 / q;
        Self::normalised(
            [(1.0 + cos) / 2.0, -1.0 - cos, (1.0 + cos) / 2.0],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        )
    }

    pub fn peak(frequency: f64, q: f64, decibels: f64, rate: f64) -> Self {
        let (sin, cos) = (2.0 * PI * frequency / rate).sin_cos();
        let gain = 10f64.powf(decibels / 40.0);
        let alpha = sin / 2.0 / q;
        Self::normalised(
            [1.0 + alpha * gain, -2.0 * cos, 1.0 - alpha * gain],
            [1.0 + alpha / gain, -2.0 * cos, 1.0 - alpha / gain],
        )
    }

    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }

    pub fn flush(&mut self) {
        if self.z[0].abs() < SILENCE && self.z[1].abs() < SILENCE {
            self.z = [0.0; 2];
        }
    }

    pub fn clear(&mut self) {
        self.z = [0.0; 2];
    }
}

#[inline]
pub(super) fn cascade(filters: &mut [Biquad], x: f64) -> f64 {
    filters.iter_mut().fold(x, |x, filter| filter.process(x))
}

/// The cascade over a whole block, in place. The filters are copied so their memory stays in
/// registers; a few at a time fit.
#[inline]
pub(super) fn cascade_block<const N: usize>(filters: &mut [Biquad], block: &mut [f64]) {
    for group in filters.chunks_mut(N) {
        match <&mut [Biquad; N]>::try_from(&mut *group) {
            Ok(group) => {
                let mut held = *group;
                for x in block.iter_mut() {
                    *x = cascade(&mut held, *x);
                }
                *group = held;
            }
            Err(_) => {
                for x in block.iter_mut() {
                    *x = cascade(group, *x);
                }
            }
        }
    }
}
