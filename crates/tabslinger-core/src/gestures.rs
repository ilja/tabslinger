//! The arpeggio of a beat and the marks for the guitar's volume knob and wah pedal.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::Strum;

/// The time between the strings of an arpeggio, as a note value.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
pub enum ArpeggioSpeed {
    #[serde(rename = "1/16")]
    Sixteenth,
    #[default]
    #[serde(rename = "1/32")]
    ThirtySecond,
    #[serde(rename = "1/64")]
    SixtyFourth,
}

/// A chord rolled one string after the other, from the beat on.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Arpeggio {
    /// down starts at the lowest-sounding string, up at the highest.
    pub direction: Strum,
    /// Default 1/32.
    #[serde(default)]
    pub speed: ArpeggioSpeed,
}

/// The volume knob turned over the marked beats.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Swell {
    /// From silence to full: the pick is not heard.
    In,
    /// From full to silence.
    Out,
    /// In over the first half, out over the second.
    Both,
}

/// Where the wah pedal stands from a beat on.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Wah {
    /// o: the toe down, bright.
    Open,
    /// +: the heel down, dark.
    Closed,
    /// The pedal is switched off.
    Off,
}
