//! The song model: song > track > bar > voice > beat > note.

use crate::{BarFill, Duration, Fraction, Key, TimeSignature, Tuning};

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
    /// Tied from the note on the same string in the beat just before, in this voice, also
    /// across a barline. The tie belongs to the second note.
    pub tied: bool,
}

impl Note {
    /// An untied note.
    pub const fn new(string: u8, fret: Fret) -> Self {
        Self {
            string,
            fret,
            tied: false,
        }
    }
}

pub const STRING_COUNT: u8 = 6;
pub const MAX_FRET: u8 = 24;
/// Voices per bar that commands accept.
pub const MAX_VOICES: u32 = 4;
/// Most bars a song may hold after inserting bars.
pub const MAX_BARS: u32 = 10_000;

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

impl Voice {
    /// Total time of the beats.
    pub fn length(&self) -> Fraction {
        self.beats
            .iter()
            .fold(Fraction::ZERO, |sum, beat| sum + beat.duration.length())
    }

    /// Start of every beat, in order: 0, then running sums of lengths.
    pub fn starts(&self) -> Vec<Fraction> {
        let mut starts = Vec::with_capacity(self.beats.len());
        let mut pos = Fraction::ZERO;
        for beat in &self.beats {
            starts.push(pos);
            pos = pos + beat.duration.length();
        }
        starts
    }

    /// Index of the beat that starts exactly at `pos`.
    pub fn beat_at(&self, pos: Fraction) -> Option<usize> {
        self.starts().iter().position(|&start| start == pos)
    }
}

/// One bar. Its voices may hold less or more time than the meter allows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Bar {
    pub meter: TimeSignature,
    pub voices: Vec<Voice>,
}

impl Bar {
    /// How voice `voice` (zero-based) fills the meter. A missing voice is empty.
    pub fn fill(&self, voice: usize) -> BarFill {
        let total = self.voices.get(voice).map_or(Fraction::ZERO, Voice::length);
        let meter = self.meter.length();
        match total.cmp(&meter) {
            std::cmp::Ordering::Equal => BarFill::Full,
            std::cmp::Ordering::Less => BarFill::Short(meter - total),
            std::cmp::Ordering::Greater => BarFill::Long(total - meter),
        }
    }
}

/// One six-string instrument and its bars.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Track {
    pub name: String,
    pub tuning: Tuning,
    pub bars: Vec<Bar>,
}

/// A whole song. One key signature applies to every track.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Song {
    pub title: String,
    pub subtitle: String,
    pub tempo_bpm: u16,
    pub key: Key,
    pub tracks: Vec<Track>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BeatContent;

    fn quarter_rest() -> Beat {
        Beat {
            duration: Duration::plain(4),
            content: BeatContent::Rest,
        }
    }

    #[test]
    fn note_new_is_untied_and_constants_match_the_guitar() {
        let note = Note::new(3, Fret::Number(9));
        assert_eq!(note.string, 3);
        assert_eq!(note.fret, Fret::Number(9));
        assert!(!note.tied);
        assert_eq!(STRING_COUNT, 6);
        assert_eq!(MAX_FRET, 24);
        assert_eq!(MAX_VOICES, 4);
    }

    #[test]
    fn voice_lengths_starts_and_beat_at_are_exact() {
        let voice = Voice {
            beats: vec![quarter_rest(), quarter_rest(), quarter_rest()],
        };
        assert_eq!(voice.length(), Fraction::new(3, 4));
        assert_eq!(
            voice.starts(),
            vec![Fraction::ZERO, Fraction::new(1, 4), Fraction::new(1, 2)]
        );
        assert_eq!(voice.beat_at(Fraction::new(1, 2)), Some(2));
        assert_eq!(voice.beat_at(Fraction::new(3, 4)), None);
        let empty = Voice { beats: Vec::new() };
        assert_eq!(empty.length(), Fraction::ZERO);
        assert!(empty.starts().is_empty());
        assert_eq!(empty.beat_at(Fraction::ZERO), None);
    }
}
