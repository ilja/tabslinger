//! Playing a song: the app prepares a [`Playback`] and hands it over through a [`Remote`]; the
//! [`Engine`] on the audio thread renders it and says where it is. The audio side never
//! allocates, locks, frees or waits. No device here: whoever owns the engine pulls its blocks.

mod click;
mod engine;
mod playback;
mod preview;

pub use preview::PreviewGuitars;
mod remote;
mod status;
mod timeline;

pub use engine::Engine;
pub use playback::{Playback, PlaybackSource, amp_sound};
pub use remote::{Remote, link};
pub use status::{PlayState, Status};
pub use timeline::{Timeline, relocate};

/// What the app asks of the engine. Times are seconds in the timeline of the newest playback.
pub enum Command {
    /// An edited song or new settings. A sounding song goes on from the same written place.
    Load(Box<Playback>),
    /// Play from `from`, after one bar of clicks when `count_in`.
    Play {
        from: f64,
        count_in: bool,
    },
    /// Go on from where [`Command::Pause`] stopped.
    Resume,
    Pause,
    Stop,
    /// Move the play position.
    Seek(f64),
    Loop(bool),
    Metronome(bool),
    /// 0 to 100.
    Volume(u8),
    /// Every track and the typed notes play in this sound whatever is written, or as written
    /// with None.
    Listen(Option<crate::AmpSound>),
    /// Sound one note now, apart from the song. `guitars` replace the ones that sound them.
    Preview {
        guitars: Option<Box<PreviewGuitars>>,
        /// The sound written where the note is.
        sound: crate::AmpSound,
        string: usize,
        pick: crate::Pick,
    },
}

/// What the engine no longer needs, sent back so that it is freed off the audio thread.
pub enum Retired {
    Playback(Box<Playback>),
    Guitars(Box<PreviewGuitars>),
}
