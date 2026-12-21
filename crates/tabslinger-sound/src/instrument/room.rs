//! A small room: eight delay lines that feed each other.

use super::filter::Biquad;
use super::rate::Rate;
use super::voicing as v;

const SILENCE: f64 = 1e-20;

struct Line {
    samples: Vec<f64>,
    at: usize,
    damped: f64,
}

pub(super) struct Room {
    lines: [Line; 8],
    highpass: Biquad,
    damping: f64,
}

impl Room {
    pub fn new(rate: &Rate) -> Self {
        let scale = rate.output / v::REFERENCE_OUTPUT_RATE;
        Self {
            lines: v::ROOM_LINES.map(|length| Line {
                samples: vec![0.0; (length as f64 * scale).round() as usize],
                at: 0,
                damped: 0.0,
            }),
            highpass: Biquad::highpass(v::ROOM_HIGHPASS, rate.output),
            damping: rate.output_smoothing(v::ROOM_DAMPING),
        }
    }

    /// The left and right reflections of `x`.
    #[inline]
    pub fn process(&mut self, x: f64) -> [f64; 2] {
        let x = self.highpass.process(x * v::ROOM_INPUT);
        let mut out = [0.0; 8];
        for (line, out) in self.lines.iter_mut().zip(&mut out) {
            line.damped += (line.samples[line.at] - line.damped) * self.damping;
            if line.damped.abs() < SILENCE {
                line.damped = 0.0;
            }
            *out = line.damped;
        }
        let shared = out.iter().sum::<f64>() * 0.25;
        for (line, out) in self.lines.iter_mut().zip(out) {
            line.samples[line.at] = x + (out - shared) * v::ROOM_FEEDBACK;
            line.at += 1;
            if line.at == line.samples.len() {
                line.at = 0;
            }
        }
        self.highpass.flush();
        [
            out[0] - out[2] + out[4] - out[6],
            out[1] - out[3] + out[5] - out[7],
        ]
    }

    pub fn clear(&mut self) {
        for line in &mut self.lines {
            line.samples.fill(0.0);
            line.damped = 0.0;
            line.at = 0;
        }
        self.highpass.clear();
    }
}
