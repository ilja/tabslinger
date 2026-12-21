//! The "Agent editing" pill shown while an agent is changing the score.

use rune::El;
use rune_kit::Kit;

use crate::tabslinger_spacing::{SPACE_8, SPACE_12};

/// Height of the badge pill in logical points.
pub const BADGE_HEIGHT: f32 = 28.0;
/// Corner radius of the badge pill in logical points.
pub const BADGE_RADIUS: f32 = 14.0;
/// Diameter of the status dot in logical points.
pub const BADGE_DOT: f32 = 8.0;
/// Corner radius of the status dot in logical points.
pub const BADGE_DOT_RADIUS: f32 = 4.0;

/// The "Agent editing" pill: warning colours, a dot, label text.
pub fn agent_badge(kit: &Kit) -> El {
    rune::row()
        .h(BADGE_HEIGHT)
        .px(SPACE_12)
        .gap(SPACE_8)
        .center()
        .radius(BADGE_RADIUS)
        .fill(kit.c.warning.bg)
        .border(1.0, kit.c.warning.border)
        .child(
            rune::el()
                .size(BADGE_DOT, BADGE_DOT)
                .radius(BADGE_DOT_RADIUS)
                .fill(kit.c.bg_accent),
        )
        .child(
            rune::text("Agent editing")
                .font(rune::tok::type_::LABEL)
                .color(kit.c.warning.fg),
        )
}
