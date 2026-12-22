//! The commands that add and remove note and beat techniques.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    Accent, ArpeggioSpeed, Attack, BeatPosition, BendCurve, Fraction, FretNumber, GraceNote,
    Harmonic, LeftFinger, RakeStrings, Rasgueado, RightFinger, SlideIn, SlideOut, Strum, Tremolo,
    TrillSpeed, Vibrato, WhammyCurve,
};

/// One technique and its settings.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Technique {
    /// Hammer-on or pull-off to the next note on the string; the frets tell which.
    Legato,
    SlideOut {
        slide: SlideOut,
    },
    SlideIn {
        from: SlideIn,
    },
    Vibrato {
        #[serde(default)]
        width: Vibrato,
    },
    PalmMute,
    LetRing,
    Ghost,
    Staccato,
    Accent {
        #[serde(default)]
        strength: Accent,
    },
    Attack {
        attack: Attack,
    },
    Trill {
        fret: FretNumber,
        #[serde(default)]
        speed: TrillSpeed,
    },
    Harmonic(Harmonic),
    Bend {
        points: BendCurve,
    },
    /// The whole beat: no string.
    Whammy {
        points: WhammyCurve,
    },
    /// The whole beat: chained grace notes, in playing order. No string.
    Grace {
        notes: Vec<GraceNote>,
        #[serde(default)]
        on_beat: bool,
    },
    /// The whole beat: no string.
    TremoloPicking {
        #[serde(default)]
        speed: Tremolo,
    },
    /// The whole beat: no string.
    Strum {
        direction: Strum,
    },
    /// The whole beat: no string.
    Rasgueado {
        pattern: Rasgueado,
    },
    /// The whole beat: a down or up pick stroke sign. No string.
    /// It takes the place of rasgueado and rake, and of a strum the other way.
    PickStroke {
        direction: Strum,
    },
    /// The whole beat: the pick dragged across muted strings onto its note. No string.
    /// It takes the place of strum, rasgueado and grace.
    Rake {
        /// down comes from the lower-sounding strings, up from the higher-sounding ones.
        direction: Strum,
        #[serde(default)]
        strings: RakeStrings,
    },
    /// The whole beat: the chord rolled one string after the other, slower than a strum, the
    /// last string still within the beat. No string. It takes the place of strum,
    /// tremolo_picking, rasgueado, pick_stroke and rake.
    Arpeggio {
        /// down starts at the lowest-sounding string.
        direction: Strum,
        /// The time between the strings. Default 1/32.
        #[serde(default)]
        speed: ArpeggioSpeed,
    },
    /// The pick's edge dragged along the winding for the length of the beat. The note must be
    /// muted ("x") on string 4, 5 or 6. It takes the place of slides, palm mute and attack on
    /// the note, and of strum, tremolo_picking, rasgueado, pick_stroke, rake and arpeggio on
    /// the beat.
    PickScrape {
        /// down falls in pitch, up rises.
        direction: Strum,
    },
    LeftFinger {
        finger: LeftFinger,
    },
    RightFinger {
        finger: RightFinger,
    },
}

/// A technique without its settings, as clear_technique names it.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TechniqueKind {
    Legato,
    SlideOut,
    SlideIn,
    Vibrato,
    PalmMute,
    LetRing,
    Ghost,
    Staccato,
    Accent,
    Attack,
    Trill,
    Harmonic,
    Bend,
    Whammy,
    Grace,
    TremoloPicking,
    Strum,
    Rasgueado,
    PickStroke,
    Rake,
    Arpeggio,
    PickScrape,
    LeftFinger,
    RightFinger,
}

impl TechniqueKind {
    /// True for the techniques of a whole beat, which take no string.
    pub fn is_beat(self) -> bool {
        matches!(
            self,
            TechniqueKind::Whammy
                | TechniqueKind::Grace
                | TechniqueKind::TremoloPicking
                | TechniqueKind::Strum
                | TechniqueKind::Rasgueado
                | TechniqueKind::PickStroke
                | TechniqueKind::Rake
                | TechniqueKind::Arpeggio
        )
    }

    /// True for the techniques a command may put on every beat of a range.
    pub fn takes_range(self) -> bool {
        matches!(
            self,
            TechniqueKind::PalmMute
                | TechniqueKind::LetRing
                | TechniqueKind::Vibrato
                | TechniqueKind::Staccato
                | TechniqueKind::Accent
                | TechniqueKind::Ghost
                | TechniqueKind::Strum
                | TechniqueKind::TremoloPicking
                | TechniqueKind::PickStroke
                | TechniqueKind::Rake
                | TechniqueKind::Arpeggio
        )
    }
}

impl Technique {
    pub fn kind(&self) -> TechniqueKind {
        match self {
            Technique::Legato => TechniqueKind::Legato,
            Technique::SlideOut { .. } => TechniqueKind::SlideOut,
            Technique::SlideIn { .. } => TechniqueKind::SlideIn,
            Technique::Vibrato { .. } => TechniqueKind::Vibrato,
            Technique::PalmMute => TechniqueKind::PalmMute,
            Technique::LetRing => TechniqueKind::LetRing,
            Technique::Ghost => TechniqueKind::Ghost,
            Technique::Staccato => TechniqueKind::Staccato,
            Technique::Accent { .. } => TechniqueKind::Accent,
            Technique::Attack { .. } => TechniqueKind::Attack,
            Technique::Trill { .. } => TechniqueKind::Trill,
            Technique::Harmonic(_) => TechniqueKind::Harmonic,
            Technique::Bend { .. } => TechniqueKind::Bend,
            Technique::Whammy { .. } => TechniqueKind::Whammy,
            Technique::Grace { .. } => TechniqueKind::Grace,
            Technique::TremoloPicking { .. } => TechniqueKind::TremoloPicking,
            Technique::Strum { .. } => TechniqueKind::Strum,
            Technique::Rasgueado { .. } => TechniqueKind::Rasgueado,
            Technique::PickStroke { .. } => TechniqueKind::PickStroke,
            Technique::Rake { .. } => TechniqueKind::Rake,
            Technique::Arpeggio { .. } => TechniqueKind::Arpeggio,
            Technique::PickScrape { .. } => TechniqueKind::PickScrape,
            Technique::LeftFinger { .. } => TechniqueKind::LeftFinger,
            Technique::RightFinger { .. } => TechniqueKind::RightFinger,
        }
    }
}

/// The last beat of a range that starts at the command's beat.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RangeEnd {
    pub bar: u32,
    pub pos: Fraction,
}

/// Put a technique on the note on `string` of a beat, or on the beat itself.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SetTechnique {
    #[serde(flatten)]
    pub at: BeatPosition,
    /// The note's string, 1 to 6. Required for note techniques, not allowed for beat ones.
    /// With `to`, leave it out to mean every string.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1, max = 6))]
    pub string: Option<u8>,
    /// For palm_mute, let_ring, vibrato, staccato, accent, ghost, strum, tremolo_picking, pick_stroke, rake and arpeggio:
    /// apply to every beat up to this one. For legato and slide_out: the second note of the
    /// pair, which must be the next note on the string.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<RangeEnd>,
    pub technique: Technique,
}

/// Remove a technique.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ClearTechnique {
    #[serde(flatten)]
    pub at: BeatPosition,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1, max = 6))]
    pub string: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<RangeEnd>,
    #[serde(rename = "type")]
    pub kind: TechniqueKind,
}
