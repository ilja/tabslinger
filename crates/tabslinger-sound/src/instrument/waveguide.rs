//! One polarisation of one string: a delay loop with frequency dependent loss and stiffness, and
//! a finger that can touch a node.

use std::f64::consts::PI;

use super::delay::{DelayLine, Tap};
use super::voicing::{Decay, HIGH_FREQUENCY, REFERENCE_RATE, STIFFNESS, WOUND_STIFFNESS_STAGES};

const HIGHEST_GAIN: f64 = 0.99999;

pub(super) struct Waveguide {
    line: DelayLine,
    tap: Tap,
    /// The signal one node distance later, mixed in while a finger touches the string.
    node_tap: Tap,
    touch: f64,
    lowpass: f64,
    pole: f64,
    gain: f64,
    allpass: [[f64; 2]; WOUND_STIFFNESS_STAGES],
    stages: usize,
    stiffness: f64,
}

/// What the loop has to do at one moment.
#[derive(Clone, Copy)]
pub(super) struct LoopShape {
    /// Pitch of the string in hertz.
    pub frequency: f64,
    pub decay: Decay,
    /// Length of the loop in samples at the pitch.
    pub period: f64,
    /// Node the finger touches, as a share of the string, and how firmly, 0 to 1.
    pub node: f64,
    pub touch: f64,
}

impl Waveguide {
    pub fn new(stages: usize, rate: f64) -> Self {
        // The stiffness allpass delays low frequencies by the same time at every rate.
        let delay = (1.0 - STIFFNESS) / (1.0 + STIFFNESS) * rate / REFERENCE_RATE;
        Self {
            line: DelayLine::new(),
            tap: Tap::new(400.0),
            node_tap: Tap::new(400.0),
            touch: 0.0,
            lowpass: 0.0,
            pole: 0.0,
            gain: 0.0,
            allpass: [[0.0; 2]; WOUND_STIFFNESS_STAGES],
            stages,
            stiffness: (1.0 - delay) / (1.0 + delay),
        }
    }

    pub fn shape(&mut self, shape: LoopShape, rate: f64) {
        let w0 = 2.0 * PI * shape.frequency / rate;
        self.set_loss(shape.frequency, shape.decay, w0, rate);
        let delay = shape.period - self.filter_delay(w0) - 1.0;
        self.tap = Tap::new(delay);
        self.touch = shape.touch;
        if shape.touch > 0.0 {
            // Partials with a node at `node` repeat every `node` of a period.
            let node = shape.node.min(1.0 - shape.node);
            self.node_tap = Tap::new(delay + node * shape.period);
        }
    }

    /// Gain and one pole lowpass that give the decay times at the note and at 3 kHz.
    fn set_loss(&mut self, f0: f64, decay: Decay, w0: f64, rate: f64) {
        let per_period = |time: f64| 10f64.powf(-3.0 / (f0 * time));
        let cos0 = w0.cos();
        let cos1 = (2.0 * PI * HIGH_FREQUENCY / rate).cos();
        let want = per_period(decay.high) / per_period(decay.note);
        let want = want * want;
        let (mut low, mut high) = (0.0, 0.9999);
        for _ in 0..30 {
            let a = (low + high) / 2.0;
            // The squared magnitude at 3 kHz over that at the note.
            let ratio = (1.0 - 2.0 * a * cos0 + a * a) / (1.0 - 2.0 * a * cos1 + a * a);
            if ratio > want {
                low = a;
            } else {
                high = a;
            }
        }
        self.pole = low;
        let magnitude = (1.0 - low) / (1.0 - 2.0 * low * cos0 + low * low).sqrt();
        self.gain = (per_period(decay.note) / magnitude).min(HIGHEST_GAIN);
    }

    /// Phase delay of the loop filters at `w0`, in samples.
    fn filter_delay(&self, w0: f64) -> f64 {
        let (sin, cos) = w0.sin_cos();
        let lowpass = (self.pole * sin).atan2(1.0 - self.pole * cos) / w0;
        let c = self.stiffness;
        let numerator = (-sin).atan2(c + cos);
        let denominator = (-c * sin).atan2(1.0 + c * cos);
        lowpass - (numerator - denominator) / w0 * self.stages as f64
    }

    /// Advances one sample with `drive` added to the string, and returns what passes by.
    #[inline]
    pub fn step(&mut self, drive: f64) -> f64 {
        let mut y = self.line.read(&self.tap);
        if self.touch > 0.0 {
            y += self.touch * 0.5 * (self.line.read(&self.node_tap) - y);
        }
        self.lowpass += (1.0 - self.pole) * (y - self.lowpass);
        y = self.gain * self.lowpass;
        let c = self.stiffness;
        for state in self.allpass.iter_mut().take(self.stages) {
            let out = c * y + state[0] - c * state[1];
            state[0] = y;
            state[1] = out;
            y = out;
        }
        let out = y + drive;
        self.line.push(out);
        out
    }

    #[inline]
    pub fn read(&self, tap: &Tap) -> f64 {
        self.line.read(tap)
    }

    pub fn clear(&mut self) {
        self.line.clear();
        self.lowpass = 0.0;
        self.allpass = [[0.0; 2]; WOUND_STIFFNESS_STAGES];
    }
}
