//! A delay line that reads between samples, a chunk at a time.

use super::voicing::CONTROL_PERIOD;

/// Samples a line keeps; the longest delay is a little less. A power of two.
pub(super) const CAPACITY: usize = 8192;
const MASK: usize = CAPACITY - 1;
/// The first samples are kept a second time past the end, so every window is in one piece.
const MIRROR: usize = CHUNK + 3;
/// Samples rendered at a time: nothing about a string changes between two control periods.
pub(super) const CHUNK: usize = CONTROL_PERIOD as usize;
const SHORTEST_DELAY: f64 = 4.0;
const LONGEST_DELAY: f64 = (CAPACITY - 4) as f64;

/// A read position: whole samples back and the weights of third order Lagrange interpolation.
#[derive(Clone, Copy)]
pub(super) struct Tap {
    back: usize,
    weights: [f64; 4],
}

impl Tap {
    /// The most samples whose [`DelayLine::read`] with `behind` 0 can run ahead of the pushes.
    pub fn reach(&self) -> usize {
        self.back
    }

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
    samples: Box<[f64; CAPACITY + MIRROR]>,
    newest: usize,
    /// Samples written since the last clear; older ones read as silence.
    written: usize,
}

impl DelayLine {
    pub fn new() -> Self {
        Self {
            samples: Box::new([0.0; CAPACITY + MIRROR]),
            newest: 0,
            written: 0,
        }
    }

    /// Adds samples.
    #[inline]
    pub fn push(&mut self, samples: impl ExactSizeIterator<Item = f64>) {
        let count = samples.len();
        for sample in samples {
            self.newest = (self.newest + 1) & MASK;
            self.samples[self.newest] = sample;
            if self.newest < MIRROR {
                self.samples[CAPACITY + self.newest] = sample;
            }
        }
        self.written = (self.written + count).min(CAPACITY);
    }

    /// What `tap` reads while the newest sample goes from `self.newest - behind` on, one later
    /// for each of `out`. Every sample read has to be in the line already.
    #[inline]
    pub fn read(&self, tap: &Tap, behind: usize, out: &mut [f64]) {
        debug_assert!(out.len() <= CHUNK && out.len() <= tap.back + behind);
        // The samples around the taps, oldest first, ages before the newest sample.
        let count = out.len() + 3;
        let oldest = behind + tap.back + 2;
        let start = self.newest.wrapping_sub(oldest) & MASK;
        let mut window = &self.samples[start..start + count];
        let silent = (oldest + 1).saturating_sub(self.written);
        let mut hushed;
        if silent > 0 {
            hushed = [0.0; MIRROR];
            let silent = silent.min(count);
            hushed[silent..count].copy_from_slice(&window[silent..]);
            window = &hushed[..count];
        }
        let [w0, w1, w2, w3] = tap.weights;
        for (out, x) in out.iter_mut().zip(window.windows(4)) {
            *out = x[3] * w0 + x[2] * w1 + x[1] * w2 + x[0] * w3;
        }
    }

    pub fn clear(&mut self) {
        self.written = 0;
    }
}
