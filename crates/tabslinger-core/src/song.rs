//! The song model: song > track > bar > voice > beat > note.

use std::borrow::Cow;
use std::fmt;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{
    BarFill, BeatMarks, Duration, EndSign, Endings, Fraction, Key, Mix, NoteMarks, PlayCount,
    StartSign, Swing, TimeSignature, Tuning,
};

/// What the left hand does on a string: a fret, or a muted ("dead") string, drawn as `x`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Fret {
    Number(u8),
    Muted,
}

impl fmt::Display for Fret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fret::Number(fret) => fret.fmt(f),
            Fret::Muted => f.write_str("x"),
        }
    }
}

impl Serialize for Fret {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Fret::Number(fret) => serializer.serialize_u8(*fret),
            Fret::Muted => serializer.serialize_str("x"),
        }
    }
}

impl<'de> Deserialize<'de> for Fret {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct FretVisitor;

        impl<'de> serde::de::Visitor<'de> for FretVisitor {
            type Value = Fret;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a fret number 0 to 24 or \"x\" for a muted string")
            }

            fn visit_u64<E: serde::de::Error>(self, value: u64) -> Result<Fret, E> {
                u8::try_from(value)
                    .map(Fret::Number)
                    .map_err(|_| E::custom(format!("{value} is not a fret number")))
            }

            fn visit_i64<E: serde::de::Error>(self, value: i64) -> Result<Fret, E> {
                u8::try_from(value)
                    .map(Fret::Number)
                    .map_err(|_| E::custom(format!("{value} is not a fret number")))
            }

            fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<Fret, E> {
                if value == "x" {
                    Ok(Fret::Muted)
                } else {
                    Err(E::custom(format!(
                        "{value:?} is not a fret; use 0 to 24 or \"x\""
                    )))
                }
            }
        }

        deserializer.deserialize_any(FretVisitor)
    }
}

impl JsonSchema for Fret {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "Fret".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "oneOf": [
                {"type": "integer", "minimum": 0, "maximum": 24, "description": "Fret number."},
                {"type": "string", "const": "x", "description": "A muted string."}
            ]
        })
    }
}

/// One string of a beat. Strings count from 1 (the highest, drawn on top) to 6.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Note {
    pub string: u8,
    pub fret: Fret,
    /// Tied from the note on the same string in the beat just before, in this voice, also
    /// across a barline. The tie belongs to the second note.
    pub tied: bool,
    pub marks: NoteMarks,
}

impl Note {
    /// An untied note without marks.
    pub const fn new(string: u8, fret: Fret) -> Self {
        Self {
            string,
            fret,
            tied: false,
            marks: NoteMarks::NONE,
        }
    }
}

pub const STRING_COUNT: u8 = 6;
pub const MAX_FRET: u8 = 24;
/// Voices per bar that commands accept.
pub const MAX_VOICES: u32 = 4;
/// Most bars a song may hold after inserting bars.
pub const MAX_BARS: u32 = 10_000;
/// Most tracks a song may hold.
pub const MAX_TRACKS: usize = 32;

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
    pub marks: BeatMarks,
}

impl Beat {
    /// A rest of this length.
    pub fn rest(duration: Duration) -> Self {
        Self {
            duration,
            content: BeatContent::Rest,
            marks: BeatMarks::default(),
        }
    }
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

/// One bar of one track. Its voices may hold less or more time than the meter allows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Bar {
    pub voices: Vec<Voice>,
}

impl Bar {
    /// A bar with one empty voice.
    pub fn empty() -> Self {
        Self {
            voices: vec![Voice { beats: Vec::new() }],
        }
    }

    /// Drop the empty voices after the last one with beats. Voice 1 always stays.
    pub fn trim_voices(&mut self) {
        while self.voices.len() > 1 && self.voices.last().is_some_and(|v| v.beats.is_empty()) {
            self.voices.pop();
        }
        if self.voices.is_empty() {
            self.voices.push(Voice { beats: Vec::new() });
        }
    }

    /// How voice `voice` (zero-based) fills `meter`. A missing voice is empty.
    pub fn fill(&self, voice: usize, meter: TimeSignature) -> BarFill {
        let total = self.voices.get(voice).map_or(Fraction::ZERO, Voice::length);
        let meter = meter.length();
        match total.cmp(&meter) {
            std::cmp::Ordering::Equal => BarFill::Full,
            std::cmp::Ordering::Less => BarFill::Short(meter - total),
            std::cmp::Ordering::Greater => BarFill::Long(total - meter),
        }
    }
}

/// What every track shares in one bar. Each value is resolved per bar.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MasterBar {
    pub meter: TimeSignature,
    pub key: Key,
    pub tempo_bpm: u16,
    /// Name of the section that starts here.
    pub section: Option<String>,
    /// A repeat sign at the start of the bar.
    pub repeat_start: bool,
    /// A repeat sign at the end of the bar, with how often the passage is played.
    pub repeat_end: Option<PlayCount>,
    /// The ending numbers over the bar.
    pub ending: Endings,
    /// The swing feel of the bar.
    pub swing: Swing,
    /// Segno or Coda at the start of the bar.
    pub start_sign: Option<StartSign>,
    /// To Coda, Fine, D.C. or D.S. at the end of the bar.
    pub end_sign: Option<EndSign>,
}

pub const MIN_TEMPO: u16 = 20;
pub const MAX_TEMPO: u16 = 400;
pub const MAX_CAPO: u8 = 12;
/// Most characters of a title, subtitle, artist, track name, instrument or section name.
pub const MAX_TEXT_CHARS: usize = 200;

/// One six-string instrument and its bars.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Track {
    pub name: String,
    /// The sound for later playback.
    pub instrument: String,
    pub tuning: Tuning,
    /// Frets count from the capo.
    pub capo: u8,
    pub mix: Mix,
    pub bars: Vec<Bar>,
}

impl Track {
    /// The pitches the strings sound at fret 0: the tuning raised by the capo.
    pub fn sounding_tuning(&self) -> Tuning {
        self.tuning.with_capo(self.capo)
    }
}

/// A whole song. Every track has as many bars as `bars`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Song {
    pub title: String,
    pub subtitle: String,
    pub artist: String,
    /// Voices 2 to 4 can be written; while false they are empty.
    pub voices_enabled: bool,
    pub bars: Vec<MasterBar>,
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
            marks: Default::default(),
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
    fn frets_serialize_as_numbers_or_x_and_reject_other_strings() {
        assert_eq!(serde_json::to_value(Fret::Number(7)).unwrap(), 7);
        assert_eq!(serde_json::to_value(Fret::Muted).unwrap(), "x");
        assert_eq!(
            serde_json::from_value::<Fret>(serde_json::json!(7)).unwrap(),
            Fret::Number(7)
        );
        assert_eq!(
            serde_json::from_value::<Fret>(serde_json::json!("x")).unwrap(),
            Fret::Muted
        );
        for bad in [
            serde_json::json!("muted"),
            serde_json::json!("X"),
            serde_json::json!(-1),
            serde_json::json!(256),
        ] {
            assert!(
                serde_json::from_value::<Fret>(bad.clone()).is_err(),
                "{bad}"
            );
        }
        let schema = serde_json::to_value(schemars::schema_for!(Fret)).unwrap();
        assert_eq!(schema["oneOf"][0]["type"], "integer");
        assert_eq!(schema["oneOf"][1]["const"], "x");
        assert!(<Fret as JsonSchema>::inline_schema());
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
