//! The events of the tones: a tone is cut where the next one takes its string.

use tabslinger_core::Strum;

use super::tone::Tone;
use crate::time_map::SAME_TIME_S;
use crate::{Event, EventKind, STRINGS, TrackEvents};

/// The events of `tones` in time order, counted from the start of `span`.
pub fn events(mut tones: Vec<Tone>, span: (f64, f64)) -> TrackEvents {
    // Of two tones written at one time the later voice keeps the string.
    tones.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.voice.cmp(&b.voice)));
    let mut out = TrackEvents::default();
    for string in 0..STRINGS {
        let mut on_string = tones.iter().filter(|tone| tone.string == string).peekable();
        while let Some(tone) = on_string.next() {
            let next = on_string.peek();
            if next.is_some_and(|next| next.start - tone.start < SAME_TIME_S) {
                continue;
            }
            let limit = next.map_or(f64::INFINITY, |next| next.start);
            add(&mut out, tone, limit, span.0);
        }
    }
    // Stable, so events of one time keep the order their tone gave them.
    out.events.sort_by(|a, b| a.at.total_cmp(&b.at));
    out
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
