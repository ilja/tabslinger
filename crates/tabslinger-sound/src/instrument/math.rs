//! A `tanh` the compiler can run on many samples at once.

/// `tanh(x)` within 1e-12.
#[inline]
pub(super) fn tanh(x: f64) -> f64 {
    // Beyond 20 the result is 1 to the last bit.
    let e = exp(2.0 * x.clamp(-20.0, 20.0));
    (e - 1.0) / (e + 1.0)
}

/// `e^y` for `|y| <= 40`: a power of two times a series on the rest. No calls and no branches.
#[inline]
fn exp(y: f64) -> f64 {
    /// Adding it rounds to a whole number, which then sits in the low bits.
    const ROUND: f64 = 1.5 * (1u64 << 52) as f64;
    let shifted = y * std::f64::consts::LOG2_E + ROUND;
    let whole = shifted - ROUND;
    let rest = y - whole * std::f64::consts::LN_2;
    let mut series = 1.0 / 3_628_800.0;
    for term in [
        1.0 / 362_880.0,
        1.0 / 40_320.0,
        1.0 / 5_040.0,
        1.0 / 720.0,
        1.0 / 120.0,
        1.0 / 24.0,
        1.0 / 6.0,
        0.5,
        1.0,
        1.0,
    ] {
        series = series * rest + term;
    }
    series * f64::from_bits(shifted.to_bits().wrapping_add(1023) << 52)
}

#[cfg(test)]
mod tests {
    use super::tanh;

    #[test]
    fn tanh_stays_within_its_error_bound() {
        let worst = (-400_000..=400_000)
            .map(|i| f64::from(i) * 1e-4)
            .map(|x| (tanh(x) - x.tanh()).abs())
            .fold(0.0, f64::max);
        assert!(worst < 1e-12, "{worst}");
    }
}
