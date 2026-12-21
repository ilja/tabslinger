//! A delay line that reads between samples.

/// Samples a line keeps; the longest delay is a little less. A power of two.
pub(super) const CAPACITY: usize = 8192;
const MASK: usize = CAPACITY - 1;
const SHORTEST_DELAY: f64 = 4.0;
const LONGEST_DELAY: f64 = (CAPACITY - 4) as f64;

/// A read position: whole samples back and the weights of third order Lagrange interpolation.
#[derive(Clone, Copy)]
pub(super) struct Tap {
    back: usize,
    weights: [f64; 4],
}

impl Tap {
    /// The tap `delay` samples behind the newest sample.
    pub fn new(delay: f64) -> Self {
        let delay = delay.clamp(SHORTEST_DELAY, LONGEST_DELAY);
        let back = delay.floor();
        let f = delay - back;
        Self {
            back: back as usize,
            weights: [
                -f * (1.0 - f) * (2.0 - f) / 6.0,
                (1.0 - f * f) * (1.0 - f / 2.0),
                f * (1.0 + f) * (1.0 - f / 2.0),
                -f * (1.0 - f * f) / 6.0,
            ],
        }
    }
}

pub(super) struct DelayLine {
    samples: Box<[f64; CAPACITY]>,
    newest: usize,
    /// Samples written since the last clear; older ones read as silence.
    written: usize,
}

impl DelayLine {
    pub fn new() -> Self {
        Self {
            samples: Box::new([0.0; CAPACITY]),
            newest: 0,
            written: 0,
        }
    }

    #[inline]
    pub fn push(&mut self, sample: f64) {
        self.newest = (self.newest + 1) & MASK;
        self.samples[self.newest] = sample;
        self.written = (self.written + 1).min(CAPACITY);
    }

    #[inline]
    pub fn read(&self, tap: &Tap) -> f64 {
        // The four samples around the tap, from one newer to two older.
        let first = self.newest.wrapping_sub(tap.back).wrapping_add(1);
        let at = |age: usize| self.samples[first.wrapping_sub(age) & MASK];
        let w = &tap.weights;
        if tap.back + 2 < self.written {
            return at(0) * w[0] + at(1) * w[1] + at(2) * w[2] + at(3) * w[3];
        }
        (0..4)
            .filter(|age| tap.back + age < self.written + 1)
            .map(|age| at(age) * w[age])
            .sum()
    }

    pub fn clear(&mut self) {
        self.written = 0;
    }
}
