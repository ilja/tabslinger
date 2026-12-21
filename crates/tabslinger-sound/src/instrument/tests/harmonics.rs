use super::measure::*;
use crate::events::{EventKind, Harmonic};
use crate::instrument::amp::AmpSound;

const E2: f64 = 40.0;

/// The amplitude of the first `count` partials of the low E string between two times.
fn partials(out: &[f64], from: f64, to: f64, count: u32) -> Vec<f64> {
    (1..=count)
        .map(|k| amplitude(window(out, RATE, from, to), RATE, hertz(E2) * f64::from(k)))
        .collect()
}

#[test]
fn a_touched_node_leaves_only_its_partial_and_that_ones_multiples() {
    for (node, partial) in [(0.5, 2), (2.0 / 3.0, 3), (0.75, 4), (0.8, 5), (0.51, 2)] {
        let out = note(5, harmonic(E2, Harmonic::Touched { node }), 1.0);
        let levels = partials(&out, 0.3, 0.9, 2 * partial - 1);
        let sounding = levels[partial as usize - 1];
        for (k, level) in levels.iter().enumerate() {
            assert!(
                k as u32 + 1 == partial || *level < sounding / 10.0,
                "node {node}: partial {} is {level}, partial {partial} is {sounding}",
                k + 1
            );
        }
    }
}

#[test]
fn a_pinch_takes_the_fundamental_away_and_a_semi_harmonic_leaves_some_of_it() {
    let fundamental_share = |pick| {
        let levels = partials(&note(5, pick, 1.0), 0.2, 0.8, 8);
        levels[0] / levels[3]
    };
    let plain = fundamental_share(pick(E2));
    let pinch = fundamental_share(harmonic(E2, Harmonic::Pinch));
    let semi = fundamental_share(harmonic(E2, Harmonic::Semi));
    assert!(pinch < plain / 20.0, "pinch {pinch}, plain {plain}");
    assert!(
        semi < plain * 0.8 && semi > pinch * 5.0,
        "semi {semi}, pinch {pinch}, plain {plain}"
    );
}

#[test]
fn feedback_swells_into_a_held_overtone_and_is_stronger_distorted() {
    let held = |sound| {
        let events = vec![at(
            0.0,
            5,
            EventKind::Pick(harmonic(E2, Harmonic::Feedback)),
        )];
        played(sound, RATE, events, 6.0)
    };
    let overtone = |out: &[f64], from| partials(out, from, from + 0.4, 3)[2];
    let clean = held(AmpSound::Clean);
    let plain = note(5, pick(E2), 6.0);
    assert!(overtone(&clean, 5.0) > overtone(&clean, 1.0));
    assert!(overtone(&clean, 5.0) > overtone(&plain, 5.0) * 5.0);

    // How far the held sound stays below its attack.
    let drop =
        |out: &[f64]| decibels(window(out, RATE, 0.0, 0.4)) - decibels(window(out, RATE, 5.0, 5.4));
    let distorted = held(AmpSound::Distorted);
    assert!(
        drop(&distorted) < drop(&clean) - 3.0,
        "distorted {} dB, clean {} dB",
        drop(&distorted),
        drop(&clean)
    );
}

#[test]
fn letting_go_stops_the_feedback() {
    let events = vec![
        at(0.0, 5, EventKind::Pick(harmonic(E2, Harmonic::Feedback))),
        at(2.0, 5, EventKind::Release),
    ];
    let out = played(AmpSound::Distorted, RATE, events, 3.0);
    assert!(decibels(window(&out, RATE, 2.6, 3.0)) < decibels(window(&out, RATE, 1.6, 2.0)) - 40.0);
}
