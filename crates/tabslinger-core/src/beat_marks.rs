//! What a whole beat carries, beside its notes.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::bounded::bounded_u8;
use crate::{
    Arpeggio, Barre, Dynamic, Fret, Hairpin, MarkText, Ottava, Rake, Swell, TrackSound, Wah,
    WhammyCurve,
};

bounded_u8!(
    /// A string: 1 (highest) to 6.
    StringNumber,
    1,
    6
);

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
pub enum GraceLength {
    #[serde(rename = "1/16")]
    Sixteenth,
    #[default]
    #[serde(rename = "1/32")]
    ThirtySecond,
    #[serde(rename = "1/64")]
    SixtyFourth,
}

/// How a grace note leads to the next one, or to the beat's note.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum GraceTransition {
    Legato,
    Slide,
    Bend,
}

/// A short note played just before a beat, or right on it.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GraceNote {
    pub string: StringNumber,
    /// 0 to 24, or "x".
    pub fret: Fret,
    /// Default 1/32.
    #[serde(default)]
    pub length: GraceLength,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition: Option<GraceTransition>,
}

/// Tremolo picking speed: one to three strokes through the stem.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
pub enum Tremolo {
    #[serde(rename = "1/8")]
    Eighth,
    #[serde(rename = "1/16")]
    Sixteenth,
    #[default]
    #[serde(rename = "1/32")]
    ThirtySecond,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Strum {
    Down,
    Up,
}

/// A rasgueado finger pattern, with its rhythm where two exist.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Rasgueado {
    Ii,
    Mi,
    MiiTriplet,
    MiiAnapaest,
    PmpTriplet,
    PmpAnapaest,
    PeiTriplet,
    PeiAnapaest,
    PaiTriplet,
    PaiAnapaest,
    AmiTriplet,
    AmiAnapaest,
    Ppp,
    Amii,
    Amip,
    Eami,
    Eamii,
    Peami,
}

/// The marks of one beat; the default has none.
#[derive(Clone, Debug, Default, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BeatMarks {
    /// Chained grace notes in playing order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub grace: Vec<GraceNote>,
    /// The grace notes take time from this beat instead of the one before.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub grace_on_beat: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub whammy: Option<WhammyCurve>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tremolo: Option<Tremolo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strum: Option<Strum>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rasgueado: Option<Rasgueado>,
    /// The way the pick goes, as written over the tab.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pick_stroke: Option<Strum>,
    /// The pick dragged across muted strings onto the beat.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rake: Option<Rake>,
    /// The chord rolled string by string.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arpeggio: Option<Arpeggio>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dynamic: Option<Dynamic>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hairpin: Option<Hairpin>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fermata: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chord_name: Option<MarkText>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<MarkText>,
    /// A barre held over this beat; neighbouring beats with the same one draw as one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub barre: Option<Barre>,
    /// The staff is written an octave or two away over this beat.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub octave: Option<Ottava>,
    /// The volume knob turned over this beat.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub swell: Option<Swell>,
    /// The swell of the beat before goes on over this one, if it has the same shape: the two
    /// are one swell.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub swell_joined: bool,
    /// Where the wah pedal stands from this beat on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wah: Option<Wah>,
    /// The track's sound from this beat on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sound: Option<TrackSound>,
}

impl BeatMarks {
    /// The marks that go on every piece of a beat split across beats.
    pub(crate) fn sustained(&self) -> Self {
        Self {
            hairpin: self.hairpin,
            swell: self.swell,
            swell_joined: self.swell.is_some(),
            barre: self.barre,
            octave: self.octave,
            ..Self::default()
        }
    }

    /// Take from `over` the barre, octave sign and swell that are not set here: a beat written
    /// inside a marked passage stays inside it.
    pub(crate) fn take_staff_signs(&mut self, over: &Self) {
        self.barre = self.barre.or(over.barre);
        self.octave = self.octave.or(over.octave);
        if self.swell.is_none() {
            (self.swell, self.swell_joined) = (over.swell, over.swell_joined);
        }
    }

    /// The pick stroke that counts: none beside a rasgueado or the opposite strum, which a
    /// file can hold and which say themselves how the pick goes.
    pub fn played_pick_stroke(&self) -> Option<Strum> {
        let pick = self.pick_stroke?;
        let against = self.strum.is_some_and(|strum| strum != pick);
        (!against && self.rasgueado.is_none()).then_some(pick)
    }

    /// What a beat keeps when it becomes a rest: the score marks, as a rest plays nothing.
    pub(crate) fn without_playing(self) -> Self {
        Self {
            dynamic: self.dynamic,
            hairpin: self.hairpin,
            fermata: self.fermata,
            chord_name: self.chord_name,
            text: self.text,
            swell: self.swell,
            swell_joined: self.swell_joined,
            wah: self.wah,
            sound: self.sound,
            barre: self.barre,
            octave: self.octave,
            ..Self::default()
        }
    }
}
