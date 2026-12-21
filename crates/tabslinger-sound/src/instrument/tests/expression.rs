use std::f64::consts::PI;

use super::measure::*;
use crate::events::{Event, EventKind, Pick};
use crate::instrument::amp::AmpSound;

const A4: f64 = 69.0;

fn a4_with(changes: impl IntoIterator<Item = Event>, seconds: f64) -> Vec<f64> {
    let mut events = vec![at(0.0, 0, EventKind::Pick(pick(A4)))];
    events.extend(changes);
    played(AmpSound::Clean, RATE, events, seconds)
}

fn semitones(out: &[f64], from: f64, to: f64, expected: f64) -> f64 {
    let cents = cents_off(window(out, RATE, from, to), RATE, hertz(expected));
    expected - A4 + cents / 100.0
}

#[test]
fn a_bend_rises_by_its_depth_and_the_next_pick_ends_it() {
    let bend = EventKind::Bend {
        semitones: 2.0,
        over: 0.2,
    };
    let out = a4_with(
        [at(0.1, 0, bend), at(1.0, 0, EventKind::Pick(pick(A4)))],
        1.6,
    );
    let halfway = semitones(&out, 0.19, 0.23, A4 + 1.0);
    assert!((0.5..1.5).contains(&halfway), "{halfway} on the way");
    let top = semitones(&out, 0.6, 0.9, A4 + 2.0);
    assert!((top - 2.0).abs() < 0.05, "{top} at the top");
    let after = semitones(&out, 1.2, 1.5, A4);
    assert!(after.abs() < 0.05, "{after} after the next pick");
}

#[test]
fn vibrato_reaches_its_depth() {
    let (depth, speed) = (1.0, 5.2);
    let chain = (0..300).map(|i| {
        let t = f64::from(i) * 0.006;
        let swing = 0.5 * depth * (1.0 - (2.0 * PI * speed * t).cos());
        at(
            0.3 + t,
            0,
            EventKind::Bend {
                semitones: swing,
                over: 0.0,
            },
        )
    });
    let out = a4_with(chain, 1.6);
    let pitches: Vec<f64> = (0..80)
        .map(|i| 0.6 + f64::from(i) * 0.01)
        .map(|t| semitones(&out, t, t + 0.04, A4 + depth / 2.0))
        .collect();
    let low = pitches.iter().copied().fold(f64::MAX, f64::min);
    let high = pitches.iter().copied().fold(f64::MIN, f64::max);
    let swing = high - low;
    assert!((0.75..1.1).contains(&swing), "swings {swing} semitones");
}

#[test]
fn a_slide_and_a_hammer_on_move_the_sounding_string() {
    let out = a4_with(
        [
            at(
                0.2,
                0,
                EventKind::Slide {
                    pitch: A4 + 5.0,
                    over: 0.3,
                },
            ),
            at(
                1.0,
                0,
                EventKind::Hammer {
                    pitch: A4 + 7.0,
                    velocity: 0.7,
                },
            ),
        ],
        1.6,
    );
    let slid = semitones(&out, 0.7, 0.95, A4 + 5.0);
    assert!((slid - 5.0).abs() < 0.06, "slid to {slid}");
    let hammered = semitones(&out, 1.2, 1.5, A4 + 7.0);
    assert!((hammered - 7.0).abs() < 0.06, "hammered to {hammered}");
}

#[test]
fn a_released_or_dead_note_stops_quickly() {
    let held = a4_with([], 1.0);
    let released = a4_with([at(0.3, 0, EventKind::Release)], 1.0);
    let dead = note(
        0,
        Pick {
            dead: true,
            ..pick(A4)
        },
        1.0,
    );
    let late = |out: &[f64]| decibels(window(out, RATE, 0.45, 0.55));
    assert!(late(&released) < late(&held) - 30.0);
    assert!(late(&dead) < late(&held) - 30.0);
}

#[test]
fn changes_to_a_sounding_string_do_not_click() {
    let changes = [
        EventKind::Mute { depth: 0.8 },
        EventKind::Release,
        EventKind::Slide {
            pitch: A4 - 5.0,
            over: 0.05,
        },
        EventKind::Bend {
            semitones: -2.0,
            over: 0.05,
        },
        EventKind::Hammer {
            pitch: A4 + 3.0,
            velocity: 0.75,
        },
        EventKind::Pick(pick(A4 - 7.0)),
    ];
    for change in changes {
        let out = a4_with([at(0.5, 0, change)], 0.8);
        let before = largest_step(window(&out, RATE, 0.3, 0.5));
        let attack = largest_step(window(&out, RATE, 0.0, 0.1));
        let limit = match change {
            EventKind::Pick(_) | EventKind::Hammer { .. } => attack * 1.25,
            _ => before * 1.25,
        };
        let step = largest_step(window(&out, RATE, 0.5, 0.8));
        assert!(step <= limit, "{change:?}: step {step}, limit {limit}");
    }
}
