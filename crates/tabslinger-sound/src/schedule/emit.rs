//! The events of the tones: a tone is cut where the next one takes its string.

use tabslinger_core::Strum;

use super::tone::Tone;
use crate::feel::DAMP_LEAD_S;
use crate::time_map::SAME_TIME_S;
use crate::{Event, EventKind, STRINGS, TrackEvents};

/// The events of `tones` in time order, counted from the start of `span`. `fade_ends` are the
/// times, in order, at which a fade out has turned the volume knob down.
pub fn events(mut tones: Vec<Tone>, fade_ends: &[f64], span: (f64, f64)) -> TrackEvents {
    // Of two tones written at one time the later voice keeps the string.
    tones.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.voice.cmp(&b.voice)));
    let mut out = TrackEvents::default();
    // Ahead of the tones, so that a pick at the same time keeps sounding.
    damp(&mut out, &tones, fade_ends, span.0);
    for string in 0..STRINGS {
        let mut on_string = tones.iter().filter(|tone| tone.string == string).peekable();
        while let Some(tone) = on_string.next() {
            let next = on_string.peek();
            if next.is_some_and(|next| next.start - tone.start < SAME_TIME_S) {
                continue;
            }
            let limit = next.map_or(f64::INFINITY, |next| next.start);
            let limit = limit.min(damped_at(tone, fade_ends));
            add(&mut out, tone, limit, span.0);
        }
    }
    // Stable, so events of one time keep the order their tone gave them.
    out.events.sort_by(|a, b| a.at.total_cmp(&b.at));
    out
}

/// Stop the strings before the knob comes back up, so that nothing faded out is heard again.
/// A string that hammers or slides on out of the fade keeps sounding.
fn damp(out: &mut TrackEvents, tones: &[Tone], fade_ends: &[f64], zero: f64) {
    for &end in fade_ends {
        let at = end - DAMP_LEAD_S;
        if at <= zero {
            continue;
        }
        for string in 0..STRINGS {
            let mut before = tones
                .iter()
                .filter(|tone| tone.string == string && tone.start < at)
                .peekable();
            if before.peek().is_some() && !before.any(|tone| tone.plays_on_past(end)) {
                out.events.push(Event {
                    at: at - zero,
                    string,
                    kind: EventKind::Damp,
                });
            }
        }
    }
}

/// When the first fade out over `tone` stops it.
fn damped_at(tone: &Tone, fade_ends: &[f64]) -> f64 {
    fade_ends
        .iter()
        .filter(|&&end| tone.start < end - DAMP_LEAD_S && !tone.plays_on_past(end))
        .map(|end| end - DAMP_LEAD_S)
        .next()
        .unwrap_or(f64::INFINITY)
}

/// The events of `tone`, which ends before `limit`, with times counted from `zero`.
fn add(out: &mut TrackEvents, tone: &Tone, limit: f64, zero: f64) {
    let start = tone.start;
    let end = tone.end.min(limit);
    let mut within: Vec<(f64, EventKind)> = tone
        .changes
        .iter()
        .copied()
        .chain(tone.offsets.events(start, end))
        .map(|(at, kind)| (at.max(start), kind))
        .filter(|&(at, _)| at < end - SAME_TIME_S)
        .collect();
    within.sort_by(|a, b| a.0.total_cmp(&b.0));
    // A pick right after lets go of the string itself.
    let release = (limit - end > SAME_TIME_S).then_some((end, EventKind::Release));
    let first = match tone.scrape {
        Some(direction) => EventKind::Scrape {
            up: direction == Strum::Up,
            over: end - start,
            velocity: tone.pick.velocity,
            pitch: tone.pick.pitch,
        },
        None => EventKind::Pick(tone.pick),
    };
    let events = [(start, first)].into_iter().chain(within).chain(release);
    out.events.extend(events.map(|(at, kind)| Event {
        at: (at - zero).max(0.0),
        string: tone.string,
        kind,
    }));
    out.end = out.end.max(end - zero);
}
