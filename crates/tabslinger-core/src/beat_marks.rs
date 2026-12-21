//! What a whole beat carries, beside its notes.

use serde::{Deserialize, Serialize};

use crate::WhammyCurve;

/// The marks of one beat; the default has none.
#[derive(Clone, Debug, Default, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BeatMarks {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub whammy: Option<WhammyCurve>,
}

impl BeatMarks {
    /// The marks that go on every piece of a beat split across beats.
    pub(crate) fn sustained(&self) -> Self {
        Self::default()
    }

    /// What a beat keeps when it becomes a rest: a rest plays nothing.
    pub(crate) fn without_playing(self) -> Self {
        Self { whammy: None }
    }
}
