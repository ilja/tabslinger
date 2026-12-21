//! TabSlinger's functional core: the song model (song > track > bar > voice > beat > note), exact
//! musical time, addresses and the sample songs. It depends on no UI, network or runtime crate.

mod address;
mod fraction;
mod key;
mod pitch;
mod sample_song;
mod song;
mod time_signature;
mod tuning;

pub use address::Address;
pub use fraction::{Duration, Fraction};
pub use key::{Key, Mode};
pub use pitch::{Accidental, Letter, NotatedNote, WrittenPitch, notate_voice};
pub use sample_song::{long_sample_song, sample_song};
pub use song::{Bar, Beat, BeatContent, Fret, Note, Song, Track, Voice};
pub use time_signature::TimeSignature;
pub use tuning::Tuning;
