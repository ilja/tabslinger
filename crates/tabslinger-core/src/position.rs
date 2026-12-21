//! Command positions, note values and note inputs as MCP addresses them.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{CommandError, Duration, Fraction, Fret, Tuplets};

/// Default for 1-based fields that may be omitted.
pub(crate) fn one() -> u32 {
    1
}

/// Where a beat starts, as MCP counts: 1-based track, bar and voice; `pos` from the bar start.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct BeatPosition {
    /// Track number, from 1. Default 1.
    #[serde(default = "one")]
    pub track: u32,
    /// Bar number, from 1.
    pub bar: u32,
    /// Voice 1 to 4. Default 1.
    #[serde(default = "one")]
    pub voice: u32,
    /// Where the beat starts, from the start of the bar.
    pub pos: Fraction,
}

/// One string of a beat: `{"track":1,"bar":3,"voice":1,"pos":"3/8","string":2}`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct NotePosition {
    #[serde(flatten)]
    pub beat: BeatPosition,
    /// String 1 (highest) to 6 (lowest).
    #[schemars(range(min = 1, max = 6))]
    pub string: u8,
}

/// A written length as MCP takes it: `length` 1/1..1/128, dots 0..=3, optional tuplet.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct NoteValue {
    /// The written note value: 1, 1/2, 1/4 ... 1/128.
    pub length: Fraction,
    /// Augmentation dots, 0 to 3. Default 0.
    #[serde(default)]
    #[schemars(range(max = 3))]
    pub dots: u8,
    /// Optional tuplet such as "3:2"; nested tuplets outer first, "3:2/5:4".
    #[serde(default, skip_serializing_if = "Tuplets::is_empty")]
    pub tuplet: Tuplets,
}

impl NoteValue {
    /// `1/denominator`, no dots, no tuplet.
    pub fn plain(denominator: i64) -> Self {
        Self {
            length: Fraction::new(1, denominator),
            dots: 0,
            tuplet: Tuplets::NONE,
        }
    }

    /// Errors: InvalidLength (not a note value), InvalidDots (> 3).
    pub fn duration(self) -> Result<Duration, CommandError> {
        if !self.length.is_note_value() {
            return Err(CommandError::InvalidLength {
                length: self.length,
            });
        }
        if self.dots > Duration::MAX_DOTS {
            return Err(CommandError::InvalidDots { dots: self.dots });
        }
        Ok(Duration {
            base: self.length,
            dots: self.dots,
            tuplets: self.tuplet,
        })
    }

    /// Inverse for keys: None when the duration is a gap no note value writes.
    pub fn of_duration(duration: Duration) -> Option<Self> {
        duration.base.is_note_value().then_some(Self {
            length: duration.base,
            dots: duration.dots,
            tuplet: duration.tuplets,
        })
    }
}

/// One note to write.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct NoteInput {
    #[schemars(range(min = 1, max = 6))]
    pub string: u8,
    /// 0 to 24, or "x" for a muted string.
    pub fret: Fret,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Tuplet;

    #[test]
    fn note_values_convert_to_and_from_durations() {
        assert_eq!(
            NoteValue::plain(4),
            NoteValue {
                length: Fraction::new(1, 4),
                dots: 0,
                tuplet: Tuplets::NONE
            }
        );
        assert_eq!(NoteValue::plain(4).duration().unwrap(), Duration::plain(4));
        let triplet = NoteValue {
            tuplet: Tuplet::TRIPLET.into(),
            ..NoteValue::plain(8)
        };
        let duration = triplet.duration().unwrap();
        assert_eq!(duration.base, Fraction::new(1, 8));
        assert_eq!(duration.length(), Fraction::new(1, 12));
        assert_eq!(NoteValue::of_duration(duration), Some(triplet));
        let gap = Duration {
            base: Fraction::new(1, 12),
            ..Duration::plain(4)
        };
        assert_eq!(NoteValue::of_duration(gap), None);
        let tiny = Duration {
            base: Fraction::new(1, 256),
            ..Duration::plain(4)
        };
        assert_eq!(NoteValue::of_duration(tiny), None);
    }

    #[test]
    fn note_values_validate_length_and_dots() {
        assert_eq!(
            NoteValue {
                length: Fraction::new(3, 8),
                ..NoteValue::plain(4)
            }
            .duration(),
            Err(CommandError::InvalidLength {
                length: Fraction::new(3, 8)
            })
        );
        assert_eq!(
            NoteValue {
                dots: 4,
                ..NoteValue::plain(4)
            }
            .duration(),
            Err(CommandError::InvalidDots { dots: 4 })
        );
    }

    #[test]
    fn tuplets_display_and_serialize_as_text() {
        let triplet = Tuplet::TRIPLET;
        assert_eq!(triplet.to_string(), "3:2");
        assert_eq!(serde_json::to_value(triplet).unwrap(), "3:2");
        assert_eq!(
            serde_json::from_value::<Tuplet>(serde_json::json!("3:2")).unwrap(),
            triplet
        );
        for bad in ["33:2", "0:2", "3-2"] {
            assert!(
                serde_json::from_value::<Tuplet>(serde_json::json!(bad)).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn tuplet_schema_is_an_inline_pattern_string() {
        let schema = schemars::schema_for!(Tuplet);
        let value = serde_json::to_value(&schema).unwrap();
        assert_eq!(value["type"], "string");
        assert_eq!(value["pattern"], "^[0-9]+:[0-9]+$");
        assert_eq!(
            value["description"],
            "n notes in the time of m, e.g. 3:2; 1 to 32."
        );
        assert!(<Tuplet as JsonSchema>::inline_schema());
    }

    #[test]
    fn positions_fill_defaults_and_flatten() {
        let beat: BeatPosition = serde_json::from_str(r#"{"bar":2,"pos":"1/2"}"#).unwrap();
        assert_eq!(
            beat,
            BeatPosition {
                track: 1,
                bar: 2,
                voice: 1,
                pos: Fraction::new(1, 2)
            }
        );
        let note: NotePosition =
            serde_json::from_str(r#"{"track":2,"bar":3,"voice":4,"pos":"3/8","string":2}"#)
                .unwrap();
        assert_eq!(
            note,
            NotePosition {
                beat: BeatPosition {
                    track: 2,
                    bar: 3,
                    voice: 4,
                    pos: Fraction::new(3, 8)
                },
                string: 2
            }
        );
        assert_eq!(
            serde_json::to_value(note).unwrap(),
            serde_json::json!({
                "track": 2,
                "bar": 3,
                "voice": 4,
                "pos": "3/8",
                "string": 2
            })
        );
    }

    #[test]
    fn note_value_omits_a_missing_tuplet_and_fills_defaults() {
        let value: NoteValue = serde_json::from_str(r#"{"length":"1/4"}"#).unwrap();
        assert_eq!(value, NoteValue::plain(4));
        assert_eq!(
            serde_json::to_value(value).unwrap(),
            serde_json::json!({"length": "1/4", "dots": 0})
        );
        let triplet: NoteValue =
            serde_json::from_str(r#"{"length":"1/8","tuplet":"3:2"}"#).unwrap();
        assert_eq!(
            serde_json::to_value(triplet).unwrap(),
            serde_json::json!({"length": "1/8", "dots": 0, "tuplet": "3:2"})
        );
    }

    #[test]
    fn position_schemas_carry_ranges_and_fields() {
        let beat = serde_json::to_value(schemars::schema_for!(BeatPosition)).unwrap();
        assert_eq!(beat["type"], "object");
        assert_eq!(beat["properties"]["track"]["default"], 1);
        assert_eq!(beat["properties"]["voice"]["default"], 1);
        assert_eq!(beat["required"], serde_json::json!(["bar", "pos"]));

        let note = serde_json::to_value(schemars::schema_for!(NotePosition)).unwrap();
        assert_eq!(note["type"], "object");
        assert_eq!(note["properties"]["string"]["minimum"], 1);
        assert_eq!(note["properties"]["string"]["maximum"], 6);

        let input = serde_json::to_value(schemars::schema_for!(NoteInput)).unwrap();
        assert_eq!(input["properties"]["string"]["minimum"], 1);
        assert_eq!(input["properties"]["string"]["maximum"], 6);
        assert_eq!(input["properties"]["fret"]["oneOf"][0]["maximum"], 24);

        let value = serde_json::to_value(schemars::schema_for!(NoteValue)).unwrap();
        assert_eq!(value["properties"]["dots"]["maximum"], 3);
    }
}
