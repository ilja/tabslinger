//! The last stage: peaks bend under a ceiling and nothing that is not a number gets out.

use super::voicing as v;

#[inline]
pub(super) fn limited(x: f64) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let level = x.abs();
    if level <= v::LIMITER_KNEE {
        return x as f32;
    }
    let room = v::LIMITER_CEILING - v::LIMITER_KNEE;
    let bent = v::LIMITER_KNEE + room * ((level - v::LIMITER_KNEE) / room).tanh();
    bent.copysign(x) as f32
}
