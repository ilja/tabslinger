//! What a single note carries: hammer-ons, slides, vibrato, harmonics and the other marks.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::Strum;
use crate::bounded::bounded_u8;
use crate::{Bar, BendCurve, Fret};

bounded_u8!(
    /// A fret number, 0 to 24.
    FretNumber,
    0,
    24
);

bounded_u8!(
    /// Where an artificial harmonic is touched, in semitones above the fret.
    Touch,
    1,
    24
);

impl Default for Touch {
    /// An octave up.
    fn default() -> Self {
        Self(12)
    }
}

/// How the note is left.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SlideOut {
    /// To the next note on the string, which is picked again.
    Shift,
    /// To the next note on the string without picking it.
    Legato,
    Down,
    Up,
}

impl SlideOut {
    /// True when the slide ends on the next note of the string.
    pub fn needs_next_note(self) -> bool {
        matches!(self, SlideOut::Shift | SlideOut::Legato)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SlideIn {
    Below,
    Above,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Vibrato {
    #[default]
    Slight,
    Wide,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Accent {
    #[default]
    Normal,
    Heavy,
}

/// A right hand stroke other than picking.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Attack {
    Tap,
    Slap,
    Pop,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
pub enum TrillSpeed {
    #[default]
    #[serde(rename = "1/16")]
    Sixteenth,
    #[serde(rename = "1/32")]
    ThirtySecond,
    #[serde(rename = "1/64")]
    SixtyFourth,
}

/// Quick hammering between the note and `fret` on its string.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct Trill {
    pub fret: FretNumber,
    #[serde(default)]
    pub speed: TrillSpeed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Harmonic {
    Natural,
    Artificial {
        #[serde(default)]
        touch: Touch,
    },
    Pinch,
    Tapped {
        fret: FretNumber,
    },
    Semi,
    Feedback,
}

/// A fretting-hand finger.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LeftFinger {
    Thumb,
    Index,
    Middle,
    Ring,
    Little,
}

/// A picking-hand finger, by its classical letter.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RightFinger {
    P,
    I,
    M,
    A,
    C,
}

/// The marks of one note; the default has none.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NoteMarks {
    /// Hammer-on or pull-off to the next note on this string.
    #[serde(skip_serializing_if = "is_false")]
    pub legato: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slide_out: Option<SlideOut>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slide_in: Option<SlideIn>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vibrato: Option<Vibrato>,
    #[serde(skip_serializing_if = "is_false")]
    pub palm_mute: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub let_ring: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub ghost: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub staccato: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent: Option<Accent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attack: Option<Attack>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trill: Option<Trill>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub harmonic: Option<Harmonic>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bend: Option<BendCurve>,
    /// The pick's edge dragged along the winding, falling (down) or rising (up). Only on a
    /// muted note of a wound string.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pick_scrape: Option<Strum>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left_finger: Option<LeftFinger>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub right_finger: Option<RightFinger>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

impl NoteMarks {
    pub const NONE: Self = Self {
        legato: false,
        slide_out: None,
        slide_in: None,
        vibrato: None,
        palm_mute: false,
        let_ring: false,
        ghost: false,
        staccato: false,
        accent: None,
        attack: None,
        trill: None,
        harmonic: None,
        bend: None,
        pick_scrape: None,
        left_finger: None,
        right_finger: None,
    };

    /// The marks that go on every piece of a note split across beats.
    pub(crate) fn sustained(self) -> Self {
        Self {
            palm_mute: self.palm_mute,
            let_ring: self.let_ring,
            vibrato: self.vibrato,
            ..Self::default()
        }
    }

    /// The lowest-sounding strings, 4 to 6, have a winding to scrape.
    pub const FIRST_WOUND_STRING: u8 = 4;

    /// True when `fret` can carry these marks: a muted string has no pitch to work with.
    pub(crate) fn fits(self, fret: Fret) -> bool {
        match fret {
            Fret::Muted => self == self.without_pitch_marks(),
            Fret::Number(_) => self.pick_scrape.is_none(),
        }
    }

    /// The marks a note on `fret` can keep.
    pub(crate) fn fitting(self, fret: Fret) -> Self {
        match fret {
            Fret::Muted => self.without_pitch_marks(),
            Fret::Number(_) => Self {
                pick_scrape: None,
                ..self
            },
        }
    }

    pub(crate) fn without_pitch_marks(self) -> Self {
        Self {
            legato: false,
            vibrato: None,
            trill: None,
            harmonic: None,
            bend: None,
            ..self
        }
    }

    /// True when the note leads into the next one on its string.
    pub(crate) fn needs_next_note(self) -> bool {
        self.legato || self.slide_out.is_some_and(SlideOut::needs_next_note)
    }
}

/// Where the note on `string` of beat `beat` of bar `bar` leads, in voice `voice` of one
/// track's `bars`, as (bar, beat): the directly following beat, past the note's tied
/// continuation. None when that beat has no note on the string.
pub fn next_note(
    bars: &[Bar],
    bar: usize,
    voice: usize,
    beat: usize,
    string: u8,
) -> Option<(usize, usize)> {
    bars.iter()
        .enumerate()
        .skip(bar)
        // A bar without beats is a rest.
        .map_while(|(index, data)| {
            let beats = data.voices.get(voice).map_or(&[][..], |voice| &voice.beats);
            (index == bar || !beats.is_empty()).then_some((index, beats))
        })
        .flat_map(|(index, beats)| {
            let first = if index == bar { beat + 1 } else { 0 };
            beats
                .iter()
                .enumerate()
                .skip(first)
                .map(move |(beat, data)| (index, beat, data))
        })
        .map(|(bar, beat, data)| {
            let note = data.content.notes().find(|note| note.string == string);
            (bar, beat, note)
        })
        .find(|(_, _, note)| !note.is_some_and(|note| note.tied))
        .and_then(|(bar, beat, note)| note.map(|_| (bar, beat)))
}
