//! TabSlinger's generated guitar: a song becomes timed string events, and the events become
//! audio samples. Everything is computed. No audio device, files or clock.

mod events;
mod export;
mod feel;
mod instrument;
mod lead_in;
mod play_order;
mod player;
mod schedule;
mod swing;
mod time_map;
mod wav;

pub use events::{
    ControlPoint, Event, EventKind, Harmonic, Pick, PickStyle, STRINGS, SoundChange, TrackEvents,
};
pub use export::{Export, ExportSource};
pub use instrument::{AmpSound, Carried, Guitar, GuitarOptions, MAX_TRACKS, MixTrack, Mixer, Take};
pub use play_order::{MAX_PLAYED_BARS, PlayedBar, play_order};
pub use player::{
    Command, Engine, PlayState, Playback, PlaybackSource, PreviewGuitars, Remote, Retired, Status,
    Timeline, amp_sound, link, relocate,
};
pub use schedule::{ScheduleOptions, schedule};
pub use time_map::{Place, SongPos, Speed, TimeMap};
pub use wav::{BitDepth, WAV_HEADER, wav_header, wav_samples};
