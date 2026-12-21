//! The sample rates of the instrument and the conversion of tuned coefficients to them.

use super::voicing::{REFERENCE_OUTPUT_RATE, REFERENCE_RATE};

/// Keeps sample counts far from overflowing.
const LONGEST_SECONDS: f64 = 1e7;

#[derive(Clone, Copy)]
pub(super) struct Rate {
    /// Samples per second of the output.
    pub output: f64,
    /// Internal samples per output sample.
    pub oversample: u64,
    /// Samples per second of the strings and the amp.
    pub internal: f64,
}

impl Rate {
    pub fn new(sample_rate: u32) -> Self {
        let sample_rate = sample_rate.clamp(22_050, 192_000);
        let oversample: u32 = match sample_rate {
            ..=50_000 => 4,
            50_001..=100_000 => 2,
            _ => 1,
        };
        Self {
            output: f64::from(sample_rate),
            oversample: u64::from(oversample),
            internal: f64::from(sample_rate * oversample),
        }
    }

    /// A smoothing share per internal sample (or per control period), given at the reference rate.
    pub fn smoothing(&self, share: f64) -> f64 {
        1.0 - (1.0 - share).powf(REFERENCE_RATE / self.internal)
    }

    /// A smoothing share per output sample, given at 44.1 kHz.
    pub fn output_smoothing(&self, share: f64) -> f64 {
        1.0 - (1.0 - share).powf(REFERENCE_OUTPUT_RATE / self.output)
    }

    /// The factor per internal sample of an exponential fall with this time constant.
    pub fn fall(&self, time: f64) -> f64 {
        (-1.0 / (time * self.internal)).exp()
    }

    /// Output samples in `seconds`; a negative or unknown time is the start.
    pub fn output_samples(&self, seconds: f64) -> u64 {
        (seconds.clamp(0.0, LONGEST_SECONDS) * self.output).round() as u64
    }
}
