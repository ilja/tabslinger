//! The amplifiers and their speakers.

mod clean;
mod distorted;

use clean::CleanAmp;
use distorted::DistortedAmp;

use super::rate::Rate;

/// The sound of a track: which amp the guitar plays through.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum AmpSound {
    #[default]
    Clean,
    Distorted,
}

/// How fast a level follower rises and falls, as shares per sample.
#[derive(Clone, Copy)]
struct Follower {
    level: f64,
    rise: f64,
    fall: f64,
}

impl Follower {
    fn new(rise: f64, fall: f64, rate: &Rate) -> Self {
        Self {
            level: 0.0,
            rise: rate.smoothing(rise),
            fall: rate.smoothing(fall),
        }
    }

    #[inline]
    fn follow(&mut self, level: f64) -> f64 {
        let share = if level > self.level {
            self.rise
        } else {
            self.fall
        };
        self.level += (level - self.level) * share;
        self.level
    }
}

pub(super) enum Amp {
    Clean(Box<CleanAmp>),
    Distorted(Box<DistortedAmp>),
}

impl Amp {
    pub fn new(sound: AmpSound, rate: &Rate) -> Self {
        match sound {
            AmpSound::Clean => Self::Clean(Box::new(CleanAmp::new(rate))),
            AmpSound::Distorted => Self::Distorted(Box::new(DistortedAmp::new(rate))),
        }
    }

    #[inline]
    /// Amplifies a chunk of samples in place.
    pub fn process(&mut self, block: &mut [f64]) {
        match self {
            Self::Clean(amp) => amp.process(block),
            Self::Distorted(amp) => amp.process(block),
        }
    }

    pub fn flush(&mut self) {
        match self {
            Self::Clean(amp) => amp.flush(),
            Self::Distorted(amp) => amp.flush(),
        }
    }

    pub fn clear(&mut self) {
        match self {
            Self::Clean(amp) => amp.clear(),
            Self::Distorted(amp) => amp.clear(),
        }
    }
}
