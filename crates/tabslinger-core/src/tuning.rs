//! The open-string pitches of a six-string guitar.

use std::borrow::Cow;
use std::fmt;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::{self, MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{Fret, MAX_FRET, Note};

mod presets;

pub use presets::{TUNING_PRESETS, TuningPreset, tuning_preset};

/// Open-string MIDI pitches, from string 1 (the highest, drawn on top) to string 6.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Tuning {
    pub open_midi: [u8; 6],
}

impl Tuning {
    /// E A D G B E, listed here from the high e down.
    pub const STANDARD: Self = Self {
        open_midi: [64, 59, 55, 50, 45, 40],
    };

    /// Highest open pitch, capo included, at which the top fret still sounds within MIDI.
    pub(crate) const MAX_OPEN_MIDI: u8 = 127 - MAX_FRET;

    /// The open pitches with a capo on fret `capo`. Call only when `fits_capo`.
    pub fn with_capo(self, capo: u8) -> Tuning {
        Tuning {
            open_midi: self.open_midi.map(|midi| midi.saturating_add(capo)),
        }
    }

    /// True when every fret stays within MIDI with a capo on fret `capo`.
    pub fn fits_capo(self, capo: u8) -> bool {
        self.open_midi
            .iter()
            .all(|&midi| u16::from(midi) + u16::from(capo) <= u16::from(Self::MAX_OPEN_MIDI))
    }

    /// Sounding MIDI 0..=127. None for a mute, invalid string or out-of-range sum.
    pub fn sounding_midi(self, note: Note) -> Option<u8> {
        let Fret::Number(fret) = note.fret else {
            return None;
        };
        let string = note.string.checked_sub(1)?;
        let open = *self.open_midi.get(usize::from(string))?;
        let sum = u16::from(open) + u16::from(fret);
        u8::try_from(sum).ok().filter(|&midi| midi <= 127)
    }
}

const PITCH_CLASSES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// "C-1" (0) to "G9" (127), sharps: 64 -> "E4", 38 -> "D2", 61 -> "C#4".
pub fn pitch_name(midi: u8) -> String {
    let octave = i16::from(midi / 12) - 1;
    let pitch = PITCH_CLASSES[usize::from(midi % 12)];
    format!("{pitch}{octave}")
}

/// Letter A-G, optional '#' or 'b', octave -1..=9; None outside MIDI 0..=127. "Db4" -> 61.
pub fn parse_pitch_name(text: &str) -> Option<u8> {
    let mut chars = text.chars();
    let base = match chars.next()? {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest = chars.as_str();
    let (alteration, octave_text) = if let Some(rest) = rest.strip_prefix('#') {
        (1, rest)
    } else if let Some(rest) = rest.strip_prefix('b') {
        (-1, rest)
    } else {
        (0, rest)
    };
    let octave: i16 = octave_text.parse().ok()?;
    if !(-1..=9).contains(&octave) {
        return None;
    }
    let midi = (octave + 1) * 12 + base + alteration;
    u8::try_from(midi).ok().filter(|&value| value <= 127)
}

impl Serialize for Tuning {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if *self == Self::STANDARD {
            return serializer.serialize_str("standard");
        }
        let mut map = serializer.serialize_map(Some(6))?;
        for (index, &midi) in self.open_midi.iter().enumerate() {
            map.serialize_entry(&(index + 1).to_string(), &pitch_name(midi))?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Tuning {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct TuningVisitor;

        impl<'de> Visitor<'de> for TuningVisitor {
            type Value = Tuning;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a preset id or a map of string numbers to pitch names")
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Tuning, E> {
                tuning_preset(value).ok_or_else(|| {
                    let ids: Vec<&str> = TUNING_PRESETS.iter().map(|preset| preset.id).collect();
                    E::custom(format!(
                        "unknown tuning preset {value}; presets are {}",
                        ids.join(", ")
                    ))
                })
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Tuning, A::Error> {
                let mut open_midi = [0_u8; 6];
                let mut seen = [false; 6];
                while let Some(key) = map.next_key::<String>()? {
                    let string = key
                        .parse::<usize>()
                        .ok()
                        .filter(|n| (1..=6).contains(n))
                        .ok_or_else(|| {
                            de::Error::custom(format!("{key:?} is not a string number 1 to 6"))
                        })?;
                    if seen[string - 1] {
                        return Err(de::Error::custom(format!(
                            "string {string} appears twice in the tuning"
                        )));
                    }
                    let pitch: String = map.next_value()?;
                    let midi = parse_pitch_name(&pitch).ok_or_else(|| {
                        de::Error::custom(format!("{pitch:?} is not a pitch name such as E4"))
                    })?;
                    if midi > Tuning::MAX_OPEN_MIDI {
                        return Err(de::Error::custom(format!(
                            "{pitch} is too high: fret {MAX_FRET} would sound above G9"
                        )));
                    }
                    seen[string - 1] = true;
                    open_midi[string - 1] = midi;
                }
                if !seen.iter().all(|&present| present) {
                    return Err(de::Error::custom("a tuning needs strings 1 to 6"));
                }
                Ok(Tuning { open_midi })
            }
        }

        deserializer.deserialize_any(TuningVisitor)
    }
}

impl JsonSchema for Tuning {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "Tuning".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        let ids: Vec<&str> = TUNING_PRESETS.iter().map(|preset| preset.id).collect();
        let pitch =
            serde_json::json!({"type": "string", "description": "A pitch name such as D2."});
        json_schema!({
            "oneOf": [
                {"type": "string", "enum": ids, "description": "A preset."},
                {
                    "type": "object",
                    "description": "Open pitches by string number, 1 the highest.",
                    "properties": {
                        "1": pitch, "2": pitch, "3": pitch, "4": pitch, "5": pitch, "6": pitch
                    },
                    "required": ["1", "2", "3", "4", "5", "6"],
                    "additionalProperties": false
                }
            ]
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::{Fret, Note};

    const ZERO_TUNING: Tuning = Tuning { open_midi: [0; 6] };

    fn note(string: u8, fret: Fret) -> Note {
        Note::new(string, fret)
    }

    #[test]
    fn standard_open_strings_and_fretted_notes_sound_as_documented() {
        assert_eq!(Tuning::STANDARD.open_midi, [64, 59, 55, 50, 45, 40]);
        assert_eq!(
            Tuning::STANDARD.sounding_midi(note(1, Fret::Number(0))),
            Some(64)
        );
        assert_eq!(
            Tuning::STANDARD.sounding_midi(note(6, Fret::Number(0))),
            Some(40)
        );
        assert_eq!(
            Tuning::STANDARD.sounding_midi(note(1, Fret::Number(12))),
            Some(76)
        );
    }

    #[test]
    fn alternate_tunings_add_the_fret_to_the_open_pitch() {
        let drop_d = Tuning {
            open_midi: [62, 62, 55, 50, 45, 38],
        };
        assert_eq!(drop_d.sounding_midi(note(1, Fret::Number(3))), Some(65));
        assert_eq!(drop_d.sounding_midi(note(6, Fret::Number(0))), Some(38));
        assert_eq!(
            ZERO_TUNING.sounding_midi(note(3, Fret::Number(127))),
            Some(127)
        );
    }

    #[test]
    fn mutes_and_invalid_strings_have_no_pitch() {
        for string in [0, 7, 255] {
            assert_eq!(
                Tuning::STANDARD.sounding_midi(note(string, Fret::Number(0))),
                None,
                "string {string}"
            );
        }
        assert_eq!(Tuning::STANDARD.sounding_midi(note(1, Fret::Muted)), None);
        assert_eq!(Tuning::STANDARD.sounding_midi(note(0, Fret::Muted)), None);
    }

    #[test]
    fn out_of_range_sums_are_rejected_not_wrapped_or_clamped() {
        let high = Tuning {
            open_midi: [127, 0, 0, 0, 0, 0],
        };
        assert_eq!(high.sounding_midi(note(1, Fret::Number(0))), Some(127));
        assert_eq!(high.sounding_midi(note(1, Fret::Number(1))), None);
        assert_eq!(high.sounding_midi(note(1, Fret::Number(255))), None);
        assert_eq!(ZERO_TUNING.sounding_midi(note(1, Fret::Number(128))), None);
    }

    #[test]
    fn pitch_names_cover_midi_with_sharps() {
        assert_eq!(pitch_name(64), "E4");
        assert_eq!(pitch_name(40), "E2");
        assert_eq!(pitch_name(38), "D2");
        assert_eq!(pitch_name(61), "C#4");
        assert_eq!(pitch_name(0), "C-1");
        assert_eq!(pitch_name(127), "G9");
        assert_eq!(parse_pitch_name("Db4"), Some(61));
        assert_eq!(parse_pitch_name("B#9"), None);
        assert_eq!(parse_pitch_name("H2"), None);
        for midi in 0..=127 {
            assert_eq!(parse_pitch_name(&pitch_name(midi)), Some(midi));
        }
    }

    #[test]
    fn tunings_serialize_standard_and_named_pitches() {
        assert_eq!(serde_json::to_value(Tuning::STANDARD).unwrap(), "standard");
        assert_eq!(
            serde_json::from_value::<Tuning>(serde_json::json!("standard")).unwrap(),
            Tuning::STANDARD
        );
        let drop_d = Tuning {
            open_midi: [64, 59, 55, 50, 45, 38],
        };
        let value = serde_json::to_value(drop_d).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "1": "E4", "2": "B3", "3": "G3", "4": "D3", "5": "A2", "6": "D2"
            })
        );
        assert_eq!(serde_json::from_value::<Tuning>(value).unwrap(), drop_d);
        assert_eq!(
            serde_json::from_value::<Tuning>(serde_json::json!("drop_d")).unwrap(),
            drop_d
        );
        let error = serde_json::from_value::<Tuning>(serde_json::json!("drop_z")).unwrap_err();
        assert!(error.to_string().contains("unknown tuning preset drop_z"));
        assert!(serde_json::from_value::<Tuning>(serde_json::json!({"1": "E4"})).is_err());
        assert!(
            serde_json::from_value::<Tuning>(serde_json::json!({
                "1":"E4","2":"B3","3":"G3","4":"D3","5":"A2","6":"D2","7":"E2"
            }))
            .is_err()
        );
    }

    #[test]
    fn a_capo_raises_every_open_string_and_must_leave_room_for_the_top_fret() {
        assert_eq!(
            Tuning::STANDARD.with_capo(2).open_midi,
            [66, 61, 57, 52, 47, 42]
        );
        assert!(Tuning::STANDARD.fits_capo(12));
        let high = Tuning {
            open_midi: [100, 59, 55, 50, 45, 40],
        };
        assert!(high.fits_capo(3));
        assert!(!high.fits_capo(4));
    }

    #[test]
    fn tunings_keep_every_fret_within_midi() {
        let tuning = |top: &str| {
            serde_json::from_value::<Tuning>(serde_json::json!({
                "1": top, "2": "B3", "3": "G3", "4": "D3", "5": "A2", "6": "E2"
            }))
        };
        // G7 is MIDI 103: fret 24 sounds 127.
        assert!(tuning("G7").is_ok());
        assert!(tuning("G#7").is_err());
    }
}
