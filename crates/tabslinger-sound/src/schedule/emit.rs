//! The events of the tones: a tone is cut where the next one takes its string.

use tabslinger_core::Strum;

use super::pedals::FadeEnd;
use super::tone::Tone;
use crate::feel::DAMP_LEAD_S;
use crate::time_map::SAME_TIME_S;
use crate::{Event, EventKind, STRINGS, TrackEvents};

/// The events of `tones` in time order, counted from the start of `span`. `fade_ends` are, in
/// order, where a fade out has turned the volume knob down.
pub fn events(mut tones: Vec<Tone>, fade_ends: &[FadeEnd], span: (f64, f64)) -> TrackEvents {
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
    // With the last note let go nothing is left to stop.
    let end = out.end;
    out.events
        .retain(|event| event.kind != EventKind::Damp || event.at <= end);
    // Stable, so events of one time keep the order their tone gave them.
    out.events.sort_by(|a, b| a.at.total_cmp(&b.at));
    out
}

/// Stop the strings before the knob comes back up, so that nothing faded out is heard again.
/// `tones` are in the order of their picks.
fn damp(out: &mut TrackEvents, tones: &[Tone], fade_ends: &[FadeEnd], zero: f64) {
    for string in 0..STRINGS {
        let mut picks = tones.iter().filter(|tone| tone.string == string).peekable();
        let mut sounding = None;
        for end in fade_ends {
            let at = end.at - DAMP_LEAD_S;
            if at <= zero {
                continue;
            }
            while let Some(tone) = picks.next_if(|tone| tone.start < at) {
                sounding = Some(tone);
            }
            if sounding.is_some_and(|tone| !outlasts(tone, end)) {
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
fn damped_at(tone: &Tone, fade_ends: &[FadeEnd]) -> f64 {
    let first = fade_ends.partition_point(|end| end.at - DAMP_LEAD_S <= tone.start);
    fade_ends[first..]
        .iter()
        .find(|end| !outlasts(tone, end))
        .map_or(f64::INFINITY, |end| end.at - DAMP_LEAD_S)
}

/// True when `tone` keeps sounding past `end`: it hammers or slides on out of the fade, or it
/// is held into a fade in.
fn outlasts(tone: &Tone, end: &FadeEnd) -> bool {
    tone.plays_on_past(end.at) || (end.fade_in_follows && tone.end > end.at + SAME_TIME_S)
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
