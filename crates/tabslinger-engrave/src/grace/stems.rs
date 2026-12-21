//! The stems of grace notes, with a flag on a lone one and beams on a chain.

use tabslinger_core::{Address, GraceLength};

use crate::bravura;
use crate::draw_item::{DrawItem, LineRole, Point};
use crate::grace::{EM, GraceHead, GraceInk, SCALE, STEM_THICKNESS, stem_x};

const STEM: f64 = 2.5;
const BEAM_THICKNESS: f64 = bravura::BEAM_THICKNESS * SCALE;
const BEAM_STEP: f64 = (bravura::BEAM_THICKNESS + bravura::BEAM_SPACING) * SCALE;
const STUB_BEAM: f64 = 0.7;

/// How many flags or beams a length has.
fn flag_count(length: GraceLength) -> usize {
    match length {
        GraceLength::Sixteenth => 2,
        GraceLength::ThirtySecond => 3,
        GraceLength::SixtyFourth => 4,
    }
}

/// Stems up with a flag on a lone note and beams on a chain. Returns the stem ends.
pub(super) fn stems(
    heads: &[GraceHead],
    centres: &[Point],
    address: Option<Address>,
    ink: &mut GraceInk,
) -> Vec<f64> {
    let stem = |ink: &mut GraceInk, centre: Point, tip: f64| {
        let x = stem_x(centre.x);
        ink.stems.push(DrawItem::Line {
            from: Point {
                x,
                y: centre.y - 0.11,
            },
            to: Point { x, y: tip },
            role: LineRole::Stem,
            thickness: STEM_THICKNESS,
            address,
        });
    };
    if let ([head], [centre]) = (heads, centres) {
        let flag = &bravura::FLAGS[flag_count(head.note.length) - 1];
        let pen_y = centre.y - STEM;
        let tip = pen_y - flag.stem_up_nw_y.max(0.0) * SCALE;
        stem(ink, *centre, tip);
        ink.glyphs.push(DrawItem::Glyph {
            origin: Point {
                x: stem_x(centre.x) - STEM_THICKNESS / 2.0,
                y: pen_y,
            },
            codepoint: flag.up,
            em: EM,
            address,
        });
        return vec![tip];
    }
    let (Some(first), Some(last)) = (centres.first(), centres.last()) else {
        return Vec::new();
    };
    let (x0, span) = (stem_x(first.x), stem_x(last.x) - stem_x(first.x));
    let slope = (0.5 * (last.y - first.y)).clamp(-0.5, 0.5) / span;
    let level = centres
        .iter()
        .map(|centre| centre.y - STEM - slope * (stem_x(centre.x) - x0))
        .fold(f64::INFINITY, f64::min);
    let beam_y = |x: f64| level + slope * (x - x0);
    let tips: Vec<f64> = centres
        .iter()
        .map(|centre| beam_y(stem_x(centre.x)))
        .collect();
    for (&centre, &tip) in centres.iter().zip(&tips) {
        stem(ink, centre, tip);
    }
    let counts: Vec<usize> = heads
        .iter()
        .map(|head| flag_count(head.note.length))
        .collect();
    let xs: Vec<f64> = centres.iter().map(|centre| stem_x(centre.x)).collect();
    for (from, to, depth) in beam_spans(&xs, &counts) {
        let drop = depth as f64 * BEAM_STEP;
        let corner = |x: f64, below: f64| Point {
            x,
            y: beam_y(x) + drop + below,
        };
        let (from, to) = (from - STEM_THICKNESS / 2.0, to + STEM_THICKNESS / 2.0);
        ink.beams.push(DrawItem::Beam {
            corners: [
                corner(from, 0.0),
                corner(to, 0.0),
                corner(to, BEAM_THICKNESS),
                corner(from, BEAM_THICKNESS),
            ],
            address,
        });
    }
    tips
}

/// The beams of a chain as (from x, to x, depth). A note alone at a depth gets a stub toward
/// its neighbour.
fn beam_spans(xs: &[f64], counts: &[usize]) -> Vec<(f64, f64, usize)> {
    let mut spans = Vec::new();
    let deepest = counts.iter().copied().max().unwrap_or(0);
    for depth in 0..deepest {
        let mut start = 0;
        while start < xs.len() {
            if counts[start] <= depth {
                start += 1;
                continue;
            }
            let mut end = start;
            while end + 1 < xs.len() && counts[end + 1] > depth {
                end += 1;
            }
            spans.push(match (start == end, start) {
                (false, _) => (xs[start], xs[end], depth),
                (true, 0) => (xs[start], xs[start] + STUB_BEAM, depth),
                (true, _) => (xs[start] - STUB_BEAM, xs[start], depth),
            });
            start = end + 1;
        }
    }
    spans
}
