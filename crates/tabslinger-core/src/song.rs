//! The song model: song > track > bar > voice > beat > note.

use crate::{Duration, TimeSignature, Tuning};

/// What the left hand does on a string: a fret, or a muted ("dead") string, drawn as `x`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fret {
    Number(u8),
    Muted,
}

/// One string of a beat. Strings count from 1 (the highest, drawn on top) to 6.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Note {
    pub string: u8,
    pub fret: Fret,
}

/// A rest, or the notes that start together. A chord holds each string at most once.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BeatContent {
    Rest,
    Notes { first: Note, others: Vec<Note> },
}

impl BeatContent {
    /// The notes of the beat; none for a rest.
    pub fn notes(&self) -> impl Iterator<Item = Note> + '_ {
        let (first, others) = match self {
            BeatContent::Rest => (None, [].as_slice()),
            BeatContent::Notes { first, others } => (Some(*first), others.as_slice()),
        };
        first.into_iter().chain(others.iter().copied())
    }
}

/// One rhythmic event of a voice.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Beat {
    pub duration: Duration,
    pub content: BeatContent,
}

/// Beats in playing order. A beat starts where the beats before it end; positions are derived,
/// never stored.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Voice {
    pub beats: Vec<Beat>,
}

/// One bar. Its voices may hold less or more time than the meter allows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Bar {
    pub meter: TimeSignature,
    pub voices: Vec<Voice>,
}

/// One six-string instrument and its bars.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Track {
    pub name: String,
    pub tuning: Tuning,
    pub bars: Vec<Bar>,
}

/// A whole song. The key is a label for the header until notation needs a key signature.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Song {
    pub title: String,
    pub subtitle: String,
    pub tempo_bpm: u16,
    pub key_label: String,
    pub tracks: Vec<Track>,
}
