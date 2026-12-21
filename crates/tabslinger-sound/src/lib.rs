//! TabSlinger's generated guitar: a song becomes timed string events, and the events become
//! audio samples. Everything is computed. No audio device, files or clock.

mod events;
mod instrument;

pub use events::{Event, EventKind, Harmonic, Pick, PickStyle, STRINGS, TrackEvents};
pub use instrument::{AmpSound, Guitar, GuitarOptions, MAX_TRACKS, MixTrack, Mixer, Take};
