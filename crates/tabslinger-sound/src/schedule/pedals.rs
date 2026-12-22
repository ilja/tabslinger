//! The points of one track's volume knob and wah pedal. They follow the written places, so a
//! repeated bar moves them the same way each time.

use tabslinger_core::{Fraction, PedalLine, Song};

use super::Span;
use crate::feel::PEDAL_LEAD_S;
use crate::time_map::SAME_TIME_S;
use crate::{ControlPoint, TimeMap};

/// The volume and wah points of track `track` within `span`, counted from its zero; none for a
/// control the track never marks.
pub fn pedals(
    song: &Song,
    track: usize,
    map: &TimeMap,
    span: Span,
) -> (Vec<ControlPoint>, Vec<ControlPoint>) {
    let data = &song.tracks[track];
    let meters: Vec<Fraction> = song.bars.iter().map(|bar| bar.meter.length()).collect();
    let marked = |has: fn(&tabslinger_core::BeatMarks) -> bool| {
        data.bars
            .iter()
            .flat_map(|bar| &bar.voices)
            .flat_map(|voice| &voice.beats)
            .any(|beat| has(&beat.marks))
    };
    let mut volume = Vec::new();
    if marked(|marks| marks.swell.is_some()) {
        volume = points(&data.volume_line(&meters), map, span);
    }
    let mut wah = Vec::new();
    if marked(|marks| marks.wah.is_some()) {
        wah = points(&data.wah_line(&meters), map, span);
    }
    (volume, wah)
}

fn points(line: &PedalLine, map: &TimeMap, span: Span) -> Vec<ControlPoint> {
    let mut points: Vec<ControlPoint> = Vec::new();
    for (played, bar) in map.played().iter().enumerate() {
        if map.seconds(played, Fraction::ZERO) >= span.end - SAME_TIME_S {
            continue;
        }
        for segment in line.in_bar(bar.bar) {
            let from = map.seconds(played, segment.from);
            let start = ControlPoint {
                at: from,
                value: segment.start,
            };
            match points.last() {
                Some(last) if last.value != start.value => {
                    // A jump goes ahead of its place, but not past the point before.
                    let at = (from - PEDAL_LEAD_S).max(
                        points
                            .len()
                            .checked_sub(2)
                            .map_or(0.0, |before| points[before].at),
                    );
                    points.last_mut().expect("just read").at = at;
                    points.push(ControlPoint { at, ..start });
                    points.push(start);
                }
                Some(_) => {}
                None => points.push(start),
            }
            let end = ControlPoint {
                at: map.seconds(played, segment.to),
                value: segment.end,
            };
            points.push(end);
        }
    }
    shifted(points, span.zero)
}

/// `points` counted from `zero`, with those before it gathered into one at zero.
fn shifted(points: Vec<ControlPoint>, zero: f64) -> Vec<ControlPoint> {
    let first = points.partition_point(|point| point.at <= zero);
    let entering = first.checked_sub(1).map(|before| {
        let (from, next) = (points[before], points.get(first));
        let value = match (from.value, next.and_then(|next| next.value)) {
            (Some(value), Some(target)) => {
                let next = next.expect("it has a value");
                Some(value + (target - value) * (zero - from.at) / (next.at - from.at))
            }
            _ => from.value,
        };
        ControlPoint { at: 0.0, value }
    });
    let later = points[first..].iter().map(|point| ControlPoint {
        at: point.at - zero,
        ..*point
    });
    entering.into_iter().chain(later).collect()
}
