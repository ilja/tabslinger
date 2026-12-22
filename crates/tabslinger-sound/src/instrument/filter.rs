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

/// A second order band pass that stays stable while its frequency moves (Simper's state
/// variable filter).
#[derive(Clone, Copy, Default)]
pub(super) struct Svf {
    a: [f64; 3],
    k: f64,
    z: [f64; 2],
}

impl Svf {
    pub fn tune(&mut self, frequency: f64, q: f64, rate: f64) {
        let g = (PI * (frequency / rate).clamp(1e-5, 0.45)).tan();
        self.k = 1.0 / q;
        let first = 1.0 / (1.0 + g * (g + self.k));
        self.a = [first, g * first, g * g * first];
    }

    /// The band output, which rings with the filter's Q.
    #[inline]
    pub fn band(&mut self, x: f64) -> f64 {
        let v3 = x - self.z[1];
        let v1 = self.a[0] * self.z[0] + self.a[1] * v3;
        let v2 = self.z[1] + self.a[1] * self.z[0] + self.a[2] * v3;
        self.z = [2.0 * v1 - self.z[0], 2.0 * v2 - self.z[1]];
        v1
    }

    /// The band output with a gain of 1 at the peak.
    #[inline]
    pub fn peak(&mut self, x: f64) -> f64 {
        self.band(x) * self.k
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
