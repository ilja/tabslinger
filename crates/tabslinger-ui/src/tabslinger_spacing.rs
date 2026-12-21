//! TabSlinger's spacing scale: a 4-point grid on Rune's `tok::space`. Every padding, gap and
//! margin in the views is one of these, or a named layout token built from them.

use rune::tok::space;

/// 4 points: the smallest step, between closely related items.
pub const SPACE_4: f32 = space::S1;
/// 8 points: between items in a group, and inside compact controls.
pub const SPACE_8: f32 = space::S2;
/// 12 points: inside cards and boxes.
pub const SPACE_12: f32 = space::S3;
/// 16 points: inside dialogs and roomy boxes.
pub const SPACE_16: f32 = 16.0;
/// 24 points: between sections.
pub const SPACE_24: f32 = space::S6;
