//! A track's events placed on the internal sample grid, each with its note's random variation.

use super::amp::AmpSound;
use super::rng::Rng;
use super::voicing as v;
use crate::events::{Event, EventKind, Harmonic, Pick, STRINGS, TrackEvents};

/// How one note differs from its written values, each from -1 to 1.
#[derive(Clone, Copy, Default)]
pub(super) struct Variation {
    timing: f64,
    pub velocity: f64,
    pub mute: f64,
    pub position: f64,
    pub softness: f64,
}

impl Variation {
    pub fn new(seed: u64, note: u64) -> Self {
        let mut rng = Rng::new(seed, note);
        Self {
            timing: rng.next_signed(),
            velocity: rng.next_signed(),
            mute: rng.next_signed(),
            position: rng.next_signed(),
            softness: rng.next_signed(),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Cue {
    /// Internal sample at which the event takes effect.
    pub at: u64,
    /// The internal sample it is written at; a pick may take effect a little before or after.
    pub written: u64,
    pub string: usize,
    pub kind: EventKind,
    pub variation: Variation,
    /// How deep the palm lies on each string after this cue.
    pub mutes: [f64; STRINGS],
    /// For each string, how many cues lead up to its last one that plays it.
    pub played: [usize; STRINGS],
}

fn finite(value: f64, low: f64, high: f64) -> f64 {
    if value.is_finite() {
        value.clamp(low, high)
    } else {
        low.max(0.0)
    }
}

/// The event with every value in the range the strings can play, or nothing for a string the
/// guitar does not have.
pub(super) fn playable(string: usize, kind: EventKind) -> Option<(usize, EventKind)> {
    let pitch = |p: f64| finite(p, 0.0, 127.0);
    let unit = |u: f64| finite(u, 0.0, 1.0);
    let seconds = |s: f64| finite(s, 0.0, 600.0);
    let depth = |d: f64| finite(d, 0.0, v::DEEPEST_MUTE);
    let kind = match kind {
        EventKind::Pick(pick) => EventKind::Pick(Pick {
            pitch: pitch(pick.pitch),
            velocity: unit(pick.velocity),
            mute: depth(pick.mute),
            harmonic: pick.harmonic.map(|harmonic| match harmonic {
                Harmonic::Touched { node } => Harmonic::Touched {
                    node: finite(node, 0.01, 0.99),
                },
                other => other,
            }),
            ..pick
        }),
        EventKind::Hammer { pitch: p, velocity } => EventKind::Hammer {
            pitch: pitch(p),
            velocity: unit(velocity),
        },
        EventKind::Slide { pitch: p, over } => EventKind::Slide {
            pitch: pitch(p),
            over: seconds(over),
        },
        EventKind::Bend { semitones, over } => EventKind::Bend {
            semitones: finite(semitones, -48.0, 48.0),
            over: seconds(over),
        },
        EventKind::Mute { depth: d } => EventKind::Mute { depth: depth(d) },
        EventKind::Release => EventKind::Release,
        EventKind::Damp => EventKind::Damp,
        EventKind::Scrape {
            up,
            over,
            velocity,
            pitch: p,
        } => EventKind::Scrape {
            up,
            pitch: pitch(p),
            over: seconds(over),
            velocity: unit(velocity),
        },
    };
    (string < STRINGS).then_some((string, kind))
}

/// The amp changes on the internal sample grid, in time order.
pub(super) fn turns(events: &TrackEvents, rate: f64) -> Vec<(u64, AmpSound)> {
    let mut turns: Vec<(u64, AmpSound)> = events
        .sounds
        .iter()
        .map(|change| (sample(finite(change.at, 0.0, 1e7), rate), change.sound))
        .collect();
    turns.sort_by_key(|turn| turn.0);
    turns
}

fn sample(seconds: f64, rate: f64) -> u64 {
    (seconds * rate - 1e-6).ceil().max(0.0) as u64
}

/// The events in playing order. A pick is early or late by up to `timing_spread` seconds, but
/// never passes another event of its string.
pub(super) fn cues(events: &TrackEvents, seed: u64, timing_spread: f64, rate: f64) -> Vec<Cue> {
    let playable: Vec<(f64, usize, EventKind)> = events
        .events
        .iter()
        .filter_map(|&Event { at, string, kind }| {
            playable(string, kind).map(|(string, kind)| (finite(at, 0.0, 1e7), string, kind))
        })
        .collect();

    let mut next_on_string = [f64::INFINITY; STRINGS];
    let mut next = vec![f64::INFINITY; playable.len()];
    for (i, &(at, string, _)) in playable.iter().enumerate().rev() {
        next[i] = next_on_string[string];
        next_on_string[string] = at;
    }

    let mut last_on_string = [0.0f64; STRINGS];
    let mut cues: Vec<Cue> = playable
        .iter()
        .enumerate()
        .map(|(i, &(at, string, kind))| {
            let variation = Variation::new(seed, i as u64);
            let mut played = at;
            if matches!(kind, EventKind::Pick(_)) {
                played += timing_spread * variation.timing;
            }
            let played = played.min(next[i]).max(last_on_string[string]);
            last_on_string[string] = played;
            Cue {
                at: sample(played, rate),
                written: sample(at, rate),
                string,
                kind,
                variation,
                mutes: [0.0; STRINGS],
                played: [0; STRINGS],
            }
        })
        .collect();
    cues.sort_by_key(|cue| cue.at);
    let mut mutes = [0.0; STRINGS];
    let mut played = [0; STRINGS];
    for (index, cue) in cues.iter_mut().enumerate() {
        if !matches!(cue.kind, EventKind::Mute { .. }) {
            played[cue.string] = index + 1;
        }
        cue.played = played;
        match cue.kind {
            EventKind::Pick(pick) => mutes[cue.string] = pick.mute,
            EventKind::Scrape { .. } => mutes[cue.string] = 0.0,
            EventKind::Mute { depth } => mutes[cue.string] = depth,
            _ => {}
        }
        cue.mutes = mutes;
    }
    cues
}
