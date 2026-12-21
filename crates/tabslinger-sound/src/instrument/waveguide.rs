//! One polarisation of one string: a delay loop with frequency dependent loss and stiffness, and
//! a finger that can touch a node.

use std::f64::consts::PI;

use super::delay::{CHUNK, DelayLine, Tap};
use super::voicing::{
    Decay, HIGH_FREQUENCY, PLAIN_STIFFNESS_STAGES, REFERENCE_RATE, STIFFNESS,
    WOUND_STIFFNESS_STAGES,
};

const HIGHEST_GAIN: f64 = 0.99999;
const HIGHEST_POLE: f64 = 0.9999;

pub(super) struct Waveguide {
    line: DelayLine,
    tap: Tap,
    /// The signal one node distance later, mixed in while a finger touches the string.
    node_tap: Tap,
    touch: f64,
    lowpass: f64,
    pole: f64,
    gain: f64,
    /// Phase of the lowpass at the pitch.
    lowpass_delay: f64,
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
            lowpass_delay: 0.0,
            allpass: [[0.0; 2]; WOUND_STIFFNESS_STAGES],
            stages,
            stiffness: (1.0 - delay) / (1.0 + delay),
        }
    }

    fn shape(&mut self, shape: LoopShape, at: &Pitch) {
        self.set_loss(shape.frequency, shape.decay, at.note, at.high);
        let filters = self.lowpass_delay / at.w0 + at.stiffness_delay;
        let delay = shape.period - filters - 1.0;
        self.tap = Tap::new(delay);
        self.touch = shape.touch;
        if shape.touch > 0.0 {
            // Partials with a node at `node` repeat every `node` of a period.
            let node = shape.node.min(1.0 - shape.node);
            self.node_tap = Tap::new(delay + node * shape.period);
        }
    }

    /// The samples this loop can read before it has to write.
    fn reach(&self) -> usize {
        if self.touch > 0.0 {
            self.tap.reach().min(self.node_tap.reach())
        } else {
            self.tap.reach()
        }
    }

    /// What returns from the far end of the string for the next samples.
    #[inline]
    fn returning(&self, out: &mut [f64]) {
        self.line.read(&self.tap, 0, out);
        if self.touch > 0.0 {
            let mut node = [0.0; CHUNK];
            let node = &mut node[..out.len()];
            self.line.read(&self.node_tap, 0, node);
            for (y, node) in out.iter_mut().zip(node) {
                *y += self.touch * 0.5 * (*node - *y);
            }
        }
    }

    /// Gain and one pole lowpass that give the decay times at the note and at 3 kHz.
    fn set_loss(&mut self, f0: f64, decay: Decay, (sin0, cos0): (f64, f64), cos1: f64) {
        let fall = -3.0 * std::f64::consts::LN_10 / f0;
        let want = (2.0 * fall * (1.0 / decay.high - 1.0 / decay.note)).exp();
        // The pole `a` where the squared magnitude at 3 kHz over that at the note,
        // `(1 - 2a cos0 + a^2) / (1 - 2a cos1 + a^2)`, is `want`: a^2 - 2ka + 1 = 0.
        self.pole = if want >= 1.0 {
            0.0
        } else {
            let k = (cos0 - want * cos1) / (1.0 - want);
            if k >= 1.0 {
                (1.0 / (k + (k * k - 1.0).sqrt())).min(HIGHEST_POLE)
            } else {
                HIGHEST_POLE
            }
        };
        let a = self.pole;
        let magnitude = (1.0 - a) / (1.0 - 2.0 * a * cos0 + a * a).sqrt();
        self.gain = ((fall / decay.note).exp() / magnitude).min(HIGHEST_GAIN);
        self.lowpass_delay = (a * sin0).atan2(1.0 - a * cos0);
    }

    /// What `tap` hears while the `out.len()` newest samples arrived.
    #[inline]
    pub fn heard(&self, tap: &Tap, out: &mut [f64]) {
        self.line.read(tap, out.len().saturating_sub(1), out);
    }

    pub fn clear(&mut self) {
        self.line.clear();
        self.lowpass = 0.0;
        self.allpass = [[0.0; 2]; WOUND_STIFFNESS_STAGES];
    }
}

/// The sines and cosines both polarisations of a string are shaped with.
struct Pitch {
    w0: f64,
    note: (f64, f64),
    high: f64,
    /// Phase delay of the stiffness allpasses, in samples.
    stiffness_delay: f64,
}

/// Shapes the two polarisations of one string, which sound the same pitch.
pub(super) fn shape(loops: &mut [Waveguide; 2], shapes: [LoopShape; 2], rate: f64) {
    let w0 = 2.0 * PI * shapes[0].frequency / rate;
    let note = w0.sin_cos();
    let (sin, cos) = note;
    let c = loops[0].stiffness;
    // The phase of one allpass, `(c + z^-1) / (1 + c z^-1)`.
    let phase = ((1.0 - c * c) * sin).atan2(2.0 * c + (1.0 + c * c) * cos);
    let at = Pitch {
        w0,
        note,
        stiffness_delay: phase / w0 * loops[0].stages as f64,
        high: (2.0 * PI * HIGH_FREQUENCY / rate).cos(),
    };
    for (waveguide, shape) in loops.iter_mut().zip(shapes) {
        waveguide.shape(shape, &at);
    }
}

/// Advances both polarisations one sample for each of `drive`, which is added to them, and
/// writes what passes by to `out`. At most [`CHUNK`] samples.
#[inline]
pub(super) fn run(loops: &mut [Waveguide; 2], drive: &[[f64; 2]], out: &mut [[f64; 2]]) {
    let mut done = 0;
    while done < drive.len() {
        let len = (drive.len() - done)
            .min(loops[0].reach())
            .min(loops[1].reach());
        let (drive, out) = (&drive[done..done + len], &mut out[done..done + len]);
        match loops[0].stages {
            WOUND_STIFFNESS_STAGES => recirculate::<WOUND_STIFFNESS_STAGES>(loops, drive, out),
            _ => recirculate::<PLAIN_STIFFNESS_STAGES>(loops, drive, out),
        }
        done += len;
    }
}

/// The loss, the stiffness and the drive, the two polarisations side by side.
#[inline(never)]
fn recirculate<const STAGES: usize>(
    loops: &mut [Waveguide; 2],
    drive: &[[f64; 2]],
    out: &mut [[f64; 2]],
) {
    let len = drive.len();
    let mut returning = [[0.0; CHUNK]; 2];
    for (waveguide, returning) in loops.iter().zip(&mut returning) {
        waveguide.returning(&mut returning[..len]);
    }
    let [a, b] = &*loops;
    let c = a.stiffness;
    let share = [1.0 - a.pole, 1.0 - b.pole];
    let gain = [a.gain, b.gain];
    let mut lowpass = [a.lowpass, b.lowpass];
    let mut allpass: [[[f64; 2]; 2]; STAGES] =
        std::array::from_fn(|i| std::array::from_fn(|j| [a.allpass[i][j], b.allpass[i][j]]));
    for (i, (drive, out)) in drive.iter().zip(out.iter_mut()).enumerate() {
        let mut y = [0.0; 2];
        for k in 0..2 {
            lowpass[k] += share[k] * (returning[k][i] - lowpass[k]);
            y[k] = gain[k] * lowpass[k];
        }
        for [input, output] in &mut allpass {
            for k in 0..2 {
                let next = c * y[k] + input[k] - c * output[k];
                input[k] = y[k];
                output[k] = next;
                y[k] = next;
            }
        }
        *out = [y[0] + drive[0], y[1] + drive[1]];
    }
    for (k, waveguide) in loops.iter_mut().enumerate() {
        waveguide.lowpass = lowpass[k];
        for (state, stage) in waveguide.allpass.iter_mut().zip(allpass) {
            *state = [stage[0][k], stage[1][k]];
        }
        waveguide.line.push(out.iter().map(|out| out[k]));
    }
}
