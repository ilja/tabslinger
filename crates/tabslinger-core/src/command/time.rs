//! The commands for tuplets and for shifting time within a bar.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{BeatPosition, Fraction, Tuplet};

/// Put the beats that start from `pos` to `to_pos` of one bar in a tuplet.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MakeTuplet {
    #[serde(flatten)]
    pub at: BeatPosition,
    /// Start of the last beat of the range.
    pub to_pos: Fraction,
    pub tuplet: Tuplet,
}

/// Take the beat at `pos` and its whole group out of their innermost tuplet.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RemoveTuplet {
    #[serde(flatten)]
    pub at: BeatPosition,
}

/// Insert rests of `length` before the beat at `pos`; later beats of the bar move right.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct InsertTime {
    #[serde(flatten)]
    pub at: BeatPosition,
    pub length: Fraction,
}

/// Cut `length` out of the bar from the beat at `pos`; later beats of the bar move left.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DeleteTime {
    #[serde(flatten)]
    pub at: BeatPosition,
    pub length: Fraction,
}
