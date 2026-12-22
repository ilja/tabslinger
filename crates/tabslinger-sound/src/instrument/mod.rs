//! The instrument: timed string events become audio samples.
//!
//! Signal path: six string models, pickup, amp and speaker, decimation, then one room for all
//! tracks and a soft limiter. Everything a render needs is allocated beforehand.

mod amp;
mod attack;
mod decimator;
mod delay;
mod exciter;
mod feedback;
mod filter;
mod finger;
mod guitar;
mod harmonic;
mod limiter;
mod math;
mod mixer;
mod pedals;
mod pickup;
mod ramp;
mod rate;
mod rig;
mod rng;
mod room;
mod scrape;
mod string;
mod timeline;
mod transport;
mod voice;
mod voicing;
mod waveguide;

pub use amp::AmpSound;
pub use guitar::Guitar;
pub(crate) use limiter::limited;
pub use mixer::{Carried, MAX_TRACKS, MixTrack, Mixer};
pub(crate) use ramp::Ramp;
pub use voice::{GuitarOptions, Take};

#[cfg(test)]
mod tests;
