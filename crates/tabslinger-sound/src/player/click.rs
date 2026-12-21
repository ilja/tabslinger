//! The metronome's click: a short falling tone, higher on the first beat of a bar.

const ACCENT_HZ: f64 = 1_760.0;
const BEAT_HZ: f64 = 1_320.0;
const ACCENT_LEVEL: f64 = 0.5;
const BEAT_LEVEL: f64 = 0.3;
/// Seconds in which the tone falls to a third.
const DECAY: f64 = 0.008;
/// Below this the click is over.
const SILENT: f64 = 1e-4;

pub(super) struct Clicker {
    rate: f64,
    phase: f64,
    step: f64,
    level: f64,
    fall: f64,
}

impl Clicker {
    pub fn new(sample_rate: u32) -> Self {
        let rate = f64::from(sample_rate);
        Self {
            rate,
            phase: 0.0,
            step: 0.0,
            level: 0.0,
            fall: (-1.0 / (DECAY * rate)).exp(),
        }
    }

    pub fn strike(&mut self, accent: bool) {
        let (hertz, level) = if accent {
            (ACCENT_HZ, ACCENT_LEVEL)
        } else {
            (BEAT_HZ, BEAT_LEVEL)
        };
        self.phase = 0.0;
        self.step = std::f64::consts::TAU * hertz / self.rate;
        self.level = level;
    }

    /// Adds the click to `out`.
    pub fn add(&mut self, out: &mut [[f32; 2]]) {
        for frame in out {
            if self.level < SILENT {
                return;
            }
            let y = (self.phase.sin() * self.level) as f32;
            frame[0] += y;
            frame[1] += y;
            self.phase += self.step;
            self.level *= self.fall;
        }
    }
}
