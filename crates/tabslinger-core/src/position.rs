//! Command positions, note values and note inputs as MCP addresses them.

use crate::{CommandError, Duration, Fraction};

/// Where a beat starts, as MCP counts: 1-based track, bar and voice; `pos` from the bar start.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct BeatPosition {
    pub track: u32,
    pub bar: u32,
    pub voice: u32,
    pub pos: Fraction,
}

/// One string of a beat: `{"track":1,"bar":3,"voice":1,"pos":"3/8","string":2}`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct NotePosition {
    pub beat: BeatPosition,
    pub string: u8,
}

/// `n` notes in the time of `m`: "3:2" is a triplet.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Tuplet {
    pub n: u8,
    pub m: u8,
}

/// A written length as MCP takes it: `length` 1/1..1/128, dots 0..=3, optional tuplet.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct NoteValue {
    pub length: Fraction,
    pub dots: u8,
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
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct NoteInput {
    pub string: u8,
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
}
