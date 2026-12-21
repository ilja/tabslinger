use std::collections::BTreeSet;

use super::measure::*;
use crate::events::{EventKind, PickStyle};
use crate::instrument::amp::AmpSound;

/// Standard, drop D, drop C and drop B, from the highest string.
const TUNINGS: [[u8; 6]; 4] = [
    [64, 59, 55, 50, 45, 40],
    [64, 59, 55, 50, 45, 38],
    [62, 57, 53, 48, 43, 36],
    [61, 56, 52, 47, 42, 35],
];
const FRETS: u8 = 24;

#[test]
fn every_fret_of_every_string_is_in_tune() {
    let notes: BTreeSet<(usize, u8)> = TUNINGS
        .iter()
        .flat_map(|tuning| tuning.iter().enumerate())
        .flat_map(|(string, &open)| (0..=FRETS).map(move |fret| (string, open + fret)))
        .collect();
    let off: Vec<(usize, u8, f64)> = notes
        .into_iter()
        .filter_map(|(string, midi)| {
            let out = note(string, pick(f64::from(midi)), 0.45);
            let cents = cents_off(window(&out, RATE, 0.2, 0.45), RATE, hertz(f64::from(midi)));
            (cents.abs() > 5.0).then_some((string, midi, cents))
        })
        .collect();
    assert!(off.is_empty(), "string, pitch, cents: {off:?}");
}

#[test]
fn other_sample_rates_keep_the_pitch_and_the_level() {
    let render = |rate| {
        let events = vec![at(0.0, 4, EventKind::Pick(pick(52.0)))];
        played(AmpSound::Distorted, rate, events, 1.0)
    };
    let reference = render(RATE);
    for rate in [48_000, 96_000] {
        let out = render(rate);
        let cents = cents_off(window(&out, rate, 0.2, 0.6), rate, hertz(52.0));
        assert!(cents.abs() < 5.0, "{rate}: {cents} cents");
        for (from, to) in [(0.0, 0.1), (0.3, 0.5), (0.8, 1.0)] {
            let level = decibels(window(&out, rate, from, to));
            let expected = decibels(window(&reference, RATE, from, to));
            assert!(
                (level - expected).abs() < 1.0,
                "{rate} at {from}: {level} dB, not {expected}"
            );
        }
    }
}

#[test]
fn every_style_of_attack_sounds_the_fretted_pitch() {
    for style in [PickStyle::Tap, PickStyle::Slap, PickStyle::Pop] {
        let mut hit = pick(52.0);
        hit.style = style;
        let out = note(4, hit, 0.6);
        let cents = cents_off(window(&out, RATE, 0.25, 0.6), RATE, hertz(52.0));
        assert!(cents.abs() < 6.0, "{style:?}: {cents} cents");
    }
}
