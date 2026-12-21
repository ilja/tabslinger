//! How a track sounds and how loud it plays.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::bounded::bounded_u8;

bounded_u8!(
    /// How loud a track plays, 0 to 100.
    Volume,
    0,
    100
);

impl Default for Volume {
    fn default() -> Self {
        Self(80)
    }
}

/// The amp a track plays through.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum TrackSound {
    #[default]
    Clean,
    Distorted,
}

/// The playback settings of one track.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
pub struct Mix {
    pub sound: TrackSound,
    /// Two takes of the part, left and right.
    pub double_take: bool,
    pub volume: Volume,
    pub muted: bool,
    pub solo: bool,
}

/// The playback settings to change; the others stay.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MixChange {
    /// The amp: "clean" or "distorted".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<TrackSound>,
    /// Play the part twice, left and right.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub double_take: Option<bool>,
    /// 0 to 100.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<Volume>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub muted: Option<bool>,
    /// While any track is solo, only solo tracks play.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub solo: Option<bool>,
}

impl Mix {
    /// These settings with `change` made.
    pub fn changed(self, change: MixChange) -> Self {
        Self {
            sound: change.sound.unwrap_or(self.sound),
            double_take: change.double_take.unwrap_or(self.double_take),
            volume: change.volume.unwrap_or(self.volume),
            muted: change.muted.unwrap_or(self.muted),
            solo: change.solo.unwrap_or(self.solo),
        }
    }
}
