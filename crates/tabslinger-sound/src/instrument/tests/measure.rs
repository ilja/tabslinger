//! Playing single notes and measuring the result.

use std::f64::consts::PI;

use crate::events::{Event, EventKind, Harmonic, Pick, PickStyle, TrackEvents};
use crate::instrument::amp::AmpSound;
use crate::instrument::rate::Rate;
use crate::instrument::voice::{GuitarOptions, Voice};

pub const RATE: u32 = 44_100;

pub fn hertz(midi: f64) -> f64 {
    440.0 * 2f64.powf((midi - 69.0) / 12.0)
}

pub fn pick(pitch: f64) -> Pick {
    Pick {
        pitch,
        velocity: 0.75,
        mute: 0.0,
        style: PickStyle::Pick,
        dead: false,
        harmonic: None,
    }
}

pub fn harmonic(pitch: f64, harmonic: Harmonic) -> Pick {
    Pick {
        harmonic: Some(harmonic),
        ..pick(pitch)
    }
}

pub fn at(at: f64, string: usize, kind: EventKind) -> Event {
    Event { at, string, kind }
}

pub fn track(events: Vec<Event>) -> TrackEvents {
    let end = events.iter().fold(0.0, |end, event| event.at.max(end));
    TrackEvents {
        events,
        end,
        ..TrackEvents::default()
    }
}

/// The dry guitar playing `events` for `seconds`.
pub fn played(sound: AmpSound, rate: u32, events: Vec<Event>, seconds: f64) -> Vec<f64> {
    let options = GuitarOptions {
        timing_spread: 0.0,
        ..GuitarOptions::default()
    };
    let mut voice = Voice::new(sound, options, Rate::new(rate));
    voice.load(&track(events));
    let mut out = vec![0.0; (seconds * f64::from(rate)) as usize];
    voice.render(&mut out);
    out
}

/// One picked note on a clean guitar.
pub fn note(string: usize, pick: Pick, seconds: f64) -> Vec<f64> {
    played(
        AmpSound::Clean,
        RATE,
        vec![at(0.0, string, EventKind::Pick(pick))],
        seconds,
    )
}

pub fn window(samples: &[f64], rate: u32, from: f64, to: f64) -> &[f64] {
    let index = |t: f64| ((t * f64::from(rate)) as usize).min(samples.len());
    &samples[index(from)..index(to)]
}

/// The amplitude of the sine at `frequency` in `samples`, seen through a Hann window.
pub fn amplitude(samples: &[f64], rate: u32, frequency: f64) -> f64 {
    let step = 2.0 * PI * frequency / f64::from(rate);
    let (mut re, mut im) = (0.0, 0.0);
    for (i, x) in samples.iter().enumerate() {
        let hann = 0.5 - 0.5 * (2.0 * PI * i as f64 / samples.len() as f64).cos();
        let (sin, cos) = (step * i as f64).sin_cos();
        re += x * hann * cos;
        im += x * hann * sin;
    }
    4.0 * re.hypot(im) / samples.len() as f64
}

/// How far the strongest sine within a semitone of `expected` is from it, in cents.
pub fn cents_off(samples: &[f64], rate: u32, expected: f64) -> f64 {
    let at = |cents: f64| amplitude(samples, rate, expected * 2f64.powf(cents / 1200.0));
    let coarse = (-20..=20)
        .map(|i| f64::from(i) * 5.0)
        .max_by(|a, b| at(*a).total_cmp(&at(*b)))
        .unwrap();
    let (mut low, mut high) = (coarse - 5.0, coarse + 5.0);
    for _ in 0..20 {
        let third = (high - low) / 3.0;
        if at(low + third) < at(high - third) {
            low += third;
        } else {
            high -= third;
        }
    }
    (low + high) / 2.0
}

pub fn decibels(samples: &[f64]) -> f64 {
    let power = samples.iter().map(|x| x * x).sum::<f64>() / samples.len().max(1) as f64;
    10.0 * (power + 1e-30).log10()
}

pub fn largest_step(samples: &[f64]) -> f64 {
    samples
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0, f64::max)
}
