//! The commands for swing feel and for signs and jumps.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::position::one;
use crate::{Sign, SignPlace, Swing};

/// Set the swing feel from bar `bar` up to the next change. Notes stay written straight.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SetSwing {
    /// Bar number, from 1. Default 1.
    #[serde(default = "one")]
    pub bar: u32,
    pub swing: Swing,
}

/// Put a sign on a bar.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SetSign {
    /// Bar number, from 1.
    pub bar: u32,
    /// segno and coda stand at the start of the bar, the others at its end.
    pub sign: Sign,
}

/// Remove signs from a bar.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ClearSign {
    /// Bar number, from 1.
    pub bar: u32,
    /// "start" or "end"; both when left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<SignPlace>,
}
