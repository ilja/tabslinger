//! The signs that hold for the whole staff, whichever voice carries them: barre, octave sign, swell and wah.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::bounded::bounded_u8;
use crate::{Bar, Beat, BeatContent, Fraction, Fret, Swell, Wah};

bounded_u8!(
    /// The fret a barre lies on, 1 to 24.
    BarreFret,
    1,
    24
);

/// Strings 1 to this one lie under a half barre.
pub const HALF_BARRE_STRINGS: u8 = 3;

/// One finger held across the strings: drawn as "C VII", or "½C VII" for a half barre.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Barre {
    pub fret: BarreFret,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub half: bool,
}

impl Barre {
    /// "C VII" or "½C VII".
    pub fn label(self) -> String {
        let half = if self.half { "½" } else { "" };
        format!("{half}C {}", roman(self.fret.get()))
    }

    /// True for a string the barring finger lies on.
    pub fn covers(self, string: u8) -> bool {
        !self.half || string <= HALF_BARRE_STRINGS
    }

    /// The barre the notes of `beats` suggest: the lowest fret they hold, else the first; half
    /// when that fret is only held on the high strings.
    pub fn suggested<'a>(beats: impl IntoIterator<Item = &'a Beat>) -> Self {
        let held: Vec<(u8, u8)> = beats
            .into_iter()
            .flat_map(|beat| beat.content.notes())
            .filter_map(|note| match note.fret {
                Fret::Number(fret) if fret > 0 => Some((fret, note.string)),
                _ => None,
            })
            .collect();
        let lowest = held.iter().map(|&(fret, _)| fret).min().unwrap_or(1);
        let mut on_it = held.iter().filter(|&&(fret, _)| fret == lowest).peekable();
        let half = on_it.peek().is_some() && on_it.all(|&(_, string)| string <= HALF_BARRE_STRINGS);
        Self {
            fret: BarreFret::new(lowest).expect("a fret of a note"),
            half,
        }
    }
}

/// A fret number, 1 to 24, as barre marks write it.
fn roman(number: u8) -> String {
    const UNITS: [&str; 10] = ["", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX"];
    let tens = "X".repeat(usize::from(number / 10));
    tens + UNITS[usize::from(number % 10)]
}

/// Where the staff is written away from the sounding octave. The tab and the sound stay.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
pub enum Ottava {
    /// Written an octave lower than it sounds.
    #[serde(rename = "8va")]
    Up8,
    /// Written an octave higher than it sounds.
    #[serde(rename = "8vb")]
    Down8,
    #[serde(rename = "15ma")]
    Up15,
    #[serde(rename = "15mb")]
    Down15,
}

impl Ottava {
    /// Octaves the written note moves by.
    pub fn written_octaves(self) -> i8 {
        match self {
            Ottava::Up8 => -1,
            Ottava::Down8 => 1,
            Ottava::Up15 => -2,
            Ottava::Down15 => 2,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Ottava::Up8 => "8va",
            Ottava::Down8 => "8vb",
            Ottava::Up15 => "15ma",
            Ottava::Down15 => "15mb",
        }
    }

    /// The sign goes above the staff, else below it.
    pub fn is_above(self) -> bool {
        matches!(self, Ottava::Up8 | Ottava::Up15)
    }
}

impl Bar {
    /// The barre held at `pos`, from the first voice that has one there.
    pub fn barre_at(&self, pos: Fraction) -> Option<Barre> {
        self.sounding_at(pos).find_map(|beat| beat.marks.barre)
    }

    /// The octave sign over `pos`, from the first voice that has one there.
    pub fn octave_at(&self, pos: Fraction) -> Option<Ottava> {
        self.sounding_at(pos).find_map(|beat| beat.marks.octave)
    }

    /// The volume swell over `pos`, from the first voice that has one there.
    pub fn swell_at(&self, pos: Fraction) -> Option<Swell> {
        self.sounding_at(pos).find_map(|beat| beat.marks.swell)
    }

    /// The wah mark written at `pos`, from the first voice that has one there.
    pub fn wah_at(&self, pos: Fraction) -> Option<Wah> {
        self.voices.iter().find_map(|voice| {
            let beat = &voice.beats[voice.beat_at(pos)?];
            beat.marks.wah
        })
    }

    /// The beat of each voice whose time holds `pos`.
    fn sounding_at(&self, pos: Fraction) -> impl Iterator<Item = &Beat> {
        self.voices.iter().filter_map(move |voice| {
            let mut start = Fraction::ZERO;
            voice.beats.iter().find(|beat| {
                let end = start + beat.duration.length();
                let holds = start <= pos && pos < end;
                start = end;
                holds
            })
        })
    }
}

impl Beat {
    /// True when the beat starts a sound: it plays a note that no tie holds over.
    pub fn is_picked(&self) -> bool {
        self.content != BeatContent::Rest && self.content.notes().any(|note| !note.tied)
    }
}

#[cfg(test)]
mod tests;
