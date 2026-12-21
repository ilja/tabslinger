//! Command positions, note values and note inputs as MCP addresses them.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{CommandError, Duration, Fraction};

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

/// `n` notes in the time of `m`: "3:2" is a triplet.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Tuplet {
    pub n: u8,
    pub m: u8,
}

impl std::fmt::Display for Tuplet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.n, self.m)
    }
}

impl Serialize for Tuplet {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Tuplet {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let error = || serde::de::Error::custom(format!("{text:?} is not a tuplet such as 3:2"));
        let (n, m) = text.split_once(':').ok_or_else(error)?;
        let n: u8 = n.parse().map_err(|_| error())?;
        let m: u8 = m.parse().map_err(|_| error())?;
        Ok(Self { n, m })
    }
}

impl JsonSchema for Tuplet {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "Tuplet".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "pattern": "^[0-9]+:[0-9]+$",
            "description": "n notes in the time of m, e.g. 3:2; 1 to 32."
        })
    }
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
    /// Optional tuplet such as "3:2".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tuplet: Option<Tuplet>,
}

impl NoteValue {
    /// `1/denominator`, no dots, no tuplet.
    pub fn plain(denominator: i64) -> Self {
        Self {
            length: Fraction::new(1, denominator),
            dots: 0,
            tuplet: None,
        }
    }

    /// Validate and convert: base = length * m / n. Errors: InvalidLength (not
    /// `is_note_value`), InvalidDots (> 3), InvalidTuplet (n or m outside 1..=32).
    pub fn duration(self) -> Result<Duration, CommandError> {
        if !self.length.is_note_value() {
            return Err(CommandError::InvalidLength {
                length: self.length,
            });
        }
        if self.dots > Duration::MAX_DOTS {
            return Err(CommandError::InvalidDots { dots: self.dots });
        }
        let base = match self.tuplet {
            None => self.length,
            Some(tuplet) => {
                if !(1..=32).contains(&tuplet.n) || !(1..=32).contains(&tuplet.m) {
                    return Err(CommandError::InvalidTuplet {
                        n: tuplet.n,
                        m: tuplet.m,
                    });
                }
                self.length * Fraction::new(i64::from(tuplet.m), i64::from(tuplet.n))
            }
        };
        Ok(Duration {
            base,
            dots: self.dots,
        })
    }

    /// Inverse for keys: a note-value base gives `{base, dots, None}`; a base equal to a note
    /// value × 2/3 gives `{that value, dots, Some(3:2)}`; anything else None.
    pub fn of_duration(duration: Duration) -> Option<Self> {
        if duration.base.is_note_value() {
            return Some(Self {
                length: duration.base,
                dots: duration.dots,
                tuplet: None,
            });
        }
        let length = duration.base * Fraction::new(3, 2);
        if length.is_note_value() {
            Some(Self {
                length,
                dots: duration.dots,
                tuplet: Some(Tuplet { n: 3, m: 2 }),
            })
        } else {
            None
        }
    }
}

/// One note to write.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct NoteInput {
    #[schemars(range(min = 1, max = 6))]
    pub string: u8,
    #[schemars(range(max = 24))]
    pub fret: u8,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_values_convert_to_and_from_durations() {
        assert_eq!(
            NoteValue::plain(4),
            NoteValue {
                length: Fraction::new(1, 4),
                dots: 0,
                tuplet: None
            }
        );
        assert_eq!(NoteValue::plain(4).duration().unwrap(), Duration::plain(4));
        let triplet = NoteValue {
            length: Fraction::new(1, 8),
            dots: 0,
            tuplet: Some(Tuplet { n: 3, m: 2 }),
        };
        assert_eq!(triplet.duration().unwrap(), Duration::plain(12));
        let dotted = NoteValue {
            length: Fraction::new(1, 4),
            dots: 2,
            tuplet: None,
        };
        assert_eq!(
            dotted.duration().unwrap(),
            Duration {
                base: Fraction::new(1, 4),
                dots: 2
            }
        );
        assert_eq!(
            NoteValue::of_duration(Duration::plain(4)),
            Some(NoteValue::plain(4))
        );
        assert_eq!(
            NoteValue::of_duration(Duration::plain(12)),
            Some(NoteValue {
                length: Fraction::new(1, 8),
                dots: 0,
                tuplet: Some(Tuplet { n: 3, m: 2 })
            })
        );
        assert_eq!(
            NoteValue::of_duration(Duration {
                base: Fraction::new(1, 12),
                dots: 1
            }),
            Some(NoteValue {
                length: Fraction::new(1, 8),
                dots: 1,
                tuplet: Some(Tuplet { n: 3, m: 2 })
            })
        );
        assert_eq!(
            NoteValue::of_duration(Duration {
                base: Fraction::new(1, 5),
                dots: 0
            }),
            None
        );
        assert!(
            NoteValue::of_duration(Duration {
                base: Fraction::new(1, 256),
                dots: 0
            })
            .is_none()
        );
    }

    #[test]
    fn note_values_validate_length_dots_and_tuplet() {
        assert_eq!(
            NoteValue {
                length: Fraction::new(3, 8),
                dots: 0,
                tuplet: None
            }
            .duration(),
            Err(CommandError::InvalidLength {
                length: Fraction::new(3, 8)
            })
        );
        assert_eq!(
            NoteValue {
                length: Fraction::new(1, 4),
                dots: 4,
                tuplet: None
            }
            .duration(),
            Err(CommandError::InvalidDots { dots: 4 })
        );
        let bad_tuplet = NoteValue {
            length: Fraction::new(1, 4),
            dots: 0,
            tuplet: Some(Tuplet { n: 33, m: 2 }),
        };
        assert_eq!(
            bad_tuplet.duration(),
            Err(CommandError::InvalidTuplet { n: 33, m: 2 })
        );
    }

    #[test]
    fn tuplets_display_and_serialize_as_text() {
        let triplet = Tuplet { n: 3, m: 2 };
        assert_eq!(triplet.to_string(), "3:2");
        assert_eq!(serde_json::to_value(triplet).unwrap(), "3:2");
        assert_eq!(
            serde_json::from_value::<Tuplet>(serde_json::json!("3:2")).unwrap(),
            triplet
        );
        let wide: Tuplet = serde_json::from_value(serde_json::json!("33:2")).unwrap();
        assert_eq!(wide, Tuplet { n: 33, m: 2 });
        assert_eq!(
            NoteValue {
                length: Fraction::new(1, 4),
                dots: 0,
                tuplet: Some(wide)
            }
            .duration(),
            Err(CommandError::InvalidTuplet { n: 33, m: 2 })
        );
        assert!(serde_json::from_value::<Tuplet>(serde_json::json!("3-2")).is_err());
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
        assert_eq!(input["properties"]["fret"]["maximum"], 24);

        let value = serde_json::to_value(schemars::schema_for!(NoteValue)).unwrap();
        assert_eq!(value["properties"]["dots"]["maximum"], 3);
    }
}
