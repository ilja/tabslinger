//! TabSlinger's functional core: the song model (song > track > bar > voice > beat > note), exact
//! musical time, addresses and the sample songs. It depends on no UI, network or runtime crate.

mod address;
mod command;
mod command_error;
mod document;
mod editor;
mod execute;
mod fill;
mod fraction;
mod history;
mod key;
mod pitch;
mod position;
mod sample_song;
mod song;
mod time_signature;
mod tuning;

pub use address::Address;
pub use command::{
    ClearRange, Command, DeleteBars, DeleteBeat, DeleteNote, InsertBars, SetDuration, SetNote,
    SetTie, WriteBeat,
};
pub use command_error::CommandError;
pub use document::{Document, HistoryError, Outcome, StepError};
pub use editor::{Cursor, EditError, EditorKey, EditorSession, KeyEffect};
pub use execute::{Applied, Replaced, execute};
pub use fill::{BarFill, FillWarning, fill_durations, fill_warnings, tie_source};
pub use fraction::{Duration, Fraction, ParseFractionError};
pub use history::{Author, BarRef, Revision, StepInfo, Touched, diff_touched};
pub use key::{Key, Mode};
pub use pitch::{Accidental, Letter, NotatedNote, WrittenPitch, notate_voice};
pub use position::{BeatPosition, NoteInput, NotePosition, NoteValue, Tuplet};
pub use sample_song::{long_sample_song, new_document_song, sample_song};
pub use song::{
    Bar, Beat, BeatContent, Fret, MAX_BARS, MAX_FRET, MAX_VOICES, Note, STRING_COUNT, Song, Track,
    Voice,
};
pub use time_signature::TimeSignature;
pub use tuning::Tuning;
