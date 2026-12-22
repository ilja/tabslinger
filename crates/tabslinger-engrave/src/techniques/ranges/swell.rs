//! The wedge of a volume swell.

use tabslinger_core::Swell;

use super::{BREAK_GAP, Run};
use crate::draw_item::{DrawItem, Point, Segment};
use crate::stacking::{Mark, MarkClass};
use crate::techniques::System;

/// Half the height of the wedge, its box and its lines.
const OPENING: f64 = 0.6;
const BOX: f64 = 1.3;
const THICKNESS: f64 = 0.16;

/// The closed wedge of the volume knob over the tab: thin where it is silent.
pub(super) fn wedge(system: &System<'_>, run: &Run, shape: Swell) -> Mark {
    let first = &system.beats[run.first];
    let last = &system.beats[run.last];
    let start = first.x - 0.6;
    let reach = if run.goes_on {
        system.right - BREAK_GAP
    } else {
        last.end - 1.0
    };
    let width = (reach - start).max(2.0);
    let left = system.fit(start, width);
    let right = left + width;
    // (x, half height) along the wedge.
    let half = OPENING;
    let cut = |carried: bool| if carried { half / 2.0 } else { 0.0 };
    let profile: Vec<(f64, f64)> = match shape {
        Swell::In => vec![(left, cut(run.from_before)), (right, half)],
        Swell::Out => vec![(left, half), (right, cut(run.goes_on))],
        // Across a system break it closes on the far side of the break.
        Swell::Both if run.from_before && !run.goes_on => vec![(left, half), (right, 0.0)],
        Swell::Both if run.goes_on && !run.from_before => vec![(left, 0.0), (right, half)],
        Swell::Both => vec![
            (left, cut(run.from_before)),
            (left + width / 2.0, half),
            (right, cut(run.goes_on)),
        ],
    };
    let address = Some(first.address());
    Mark {
        class: MarkClass::Swell,
        left,
        right,
        height: BOX,
        bar: first.bar,
        beat: first.beat,
        draw: Box::new(move |bottom| {
            let middle = bottom - BOX / 2.0;
            let above = profile.iter().map(|&(x, half)| Point {
                x,
                y: middle - half,
            });
            let below = profile.iter().rev().map(|&(x, half)| Point {
                x,
                y: middle + half,
            });
            let mut outline = above.chain(below);
            let start = outline.next().expect("two points at least");
            let segments = outline.chain([start]).map(Segment::Line).collect();
            vec![DrawItem::Stroke {
                start,
                segments,
                thickness: THICKNESS,
                dash: None,
                address,
            }]
        }),
    }
}
