//! How one pick, tap, slap or pop sets a string going.

use super::timeline::Variation;
use super::voicing::{self as v, AttackShape};
use crate::events::{Harmonic, Pick, PickStyle};

/// The excitation of one note on one string.
#[derive(Clone, Copy, Default)]
pub(super) struct Attack {
    pub contact: f64,
    pub position: f64,
    pub softness: f64,
    pub amplitude: f64,
    pub noise: f64,
    pub thump: f64,
    pub bite: f64,
    pub rattle: Option<(f64, f64)>,
}

fn shape(style: PickStyle) -> &'static AttackShape {
    match style {
        PickStyle::Pick => &v::PICK,
        PickStyle::Tap => &v::TAP,
        PickStyle::Slap => &v::SLAP,
        PickStyle::Pop => &v::POP,
    }
}

fn harmonic_level(harmonic: Option<Harmonic>) -> f64 {
    match harmonic {
        Some(Harmonic::Touched { .. }) => v::TOUCHED_LEVEL,
        Some(Harmonic::Pinch) => v::PINCH_LEVEL,
        Some(Harmonic::Semi) => v::SEMI_LEVEL,
        Some(Harmonic::Feedback) | None => 1.0,
    }
}

impl Attack {
    /// `velocity` and `mute` already carry this note's variation.
    pub fn picked(
        pick: &Pick,
        velocity: f64,
        mute: f64,
        wound: bool,
        variation: &Variation,
    ) -> Self {
        let shape = shape(pick.style);
        let wound = f64::from(u8::from(wound));
        let muted = mute > 0.0;
        let palm_picking = muted && pick.style == PickStyle::Pick;
        let position = if palm_picking {
            v::MUTED_POSITION
        } else {
            shape.position
        };
        let palm_level = if muted { v::MUTED_AMPLITUDE } else { 1.0 };
        let dead = if pick.dead { v::DEAD_NOISE } else { 1.0 };
        Self {
            contact: shape.contact,
            position: position * (1.0 + v::POSITION_SPREAD * variation.position),
            softness: (shape.softness + shape.softness_when_soft * (1.0 - pick.velocity))
                * (1.0 + v::SOFTNESS_SPREAD * variation.softness)
                * (1.0 + v::WOUND_SOFTNESS * wound),
            amplitude: shape.amplitude
                * velocity.powf(v::VELOCITY_CURVE)
                * palm_level
                * (1.0 + v::WOUND_AMPLITUDE * wound)
                * harmonic_level(pick.harmonic),
            noise: shape.noise * velocity * (1.0 + v::WOUND_NOISE * wound) * dead,
            thump: velocity * (shape.thump + v::PALM_THUMP * mute),
            bite: shape.bite,
            rattle: shape.rattle.map(|(delay, level)| (delay, level * velocity)),
        }
    }

    /// A hammer-on or pull-off: the fretting finger alone sounds the string.
    pub fn hammered(velocity: f64) -> Self {
        Self {
            contact: 0.0,
            position: v::HAMMER_POSITION,
            softness: v::HAMMER_SOFTNESS,
            amplitude: v::HAMMER_AMPLITUDE * velocity,
            noise: v::HAMMER_NOISE * velocity,
            thump: 0.0,
            bite: 1.0,
            rattle: None,
        }
    }
}
