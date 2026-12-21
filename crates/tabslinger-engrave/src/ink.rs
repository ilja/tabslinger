//! The boxes that drawn items take, for stacking marks clear of them.

use crate::draw_item::{Bounds, DrawItem, Point, Segment, TextRole};
use crate::glyph_boxes::GLYPH_BOXES;
use crate::score_layout::PILL_HEIGHT;
use crate::text_width::text_width;

/// Longest piece of a slanted edge that one box covers.
const PIECE: f64 = 2.0;
/// Straight pieces that stand in for one curve.
const CURVE_PIECES: u8 = 8;
/// Room above and below a baseline that text takes, as shares of its size.
const ASCENT: f64 = 0.78;
const DESCENT: f64 = 0.22;

/// The boxes of all `items`.
pub(crate) fn ink_of<'a>(items: impl IntoIterator<Item = &'a DrawItem>) -> Vec<Bounds> {
    let mut boxes = Vec::new();
    for item in items {
        push_ink(item, &mut boxes);
    }
    boxes
}

/// The box around all `boxes`.
pub(crate) fn union(boxes: &[Bounds]) -> Option<Bounds> {
    boxes
        .iter()
        .map(|bounds| {
            box_between(
                bounds.at,
                Point {
                    x: bounds.at.x + bounds.width,
                    y: bounds.at.y + bounds.height,
                },
            )
        })
        .reduce(|a, b| {
            box_between(
                Point {
                    x: a.at.x.min(b.at.x),
                    y: a.at.y.min(b.at.y),
                },
                Point {
                    x: (a.at.x + a.width).max(b.at.x + b.width),
                    y: (a.at.y + a.height).max(b.at.y + b.height),
                },
            )
        })
}

/// The box from corner `a` to corner `b`.
pub(crate) fn box_between(a: Point, b: Point) -> Bounds {
    Bounds {
        at: Point {
            x: a.x.min(b.x),
            y: a.y.min(b.y),
        },
        width: (a.x - b.x).abs(),
        height: (a.y - b.y).abs(),
    }
}

fn push_ink(item: &DrawItem, boxes: &mut Vec<Bounds>) {
    match item {
        DrawItem::Glyph {
            origin,
            codepoint,
            em,
            ..
        }
        | DrawItem::BarRest {
            origin,
            codepoint,
            em,
            ..
        } => boxes.extend(glyph_bounds(*origin, *codepoint, *em)),
        DrawItem::Text {
            at,
            role,
            value,
            size,
            ..
        } => boxes.push(text_bounds(*at, *role, value, *size)),
        DrawItem::Line {
            from,
            to,
            thickness,
            ..
        } => push_edge(*from, *to, *thickness, boxes),
        DrawItem::Rect {
            at, width, height, ..
        }
        | DrawItem::SectionBox {
            at, width, height, ..
        } => boxes.push(Bounds {
            at: *at,
            width: *width,
            height: *height,
        }),
        DrawItem::Beam { corners, .. } => push_outline(corners, boxes),
        DrawItem::Polygon { points, .. } => push_outline(points, boxes),
        DrawItem::Stroke {
            start,
            segments,
            thickness,
            ..
        } => {
            for pair in flatten(*start, segments).windows(2) {
                push_edge(pair[0], pair[1], *thickness, boxes);
            }
        }
        DrawItem::GhostRest { staff, tab, .. } => {
            boxes.push(*staff);
            boxes.extend(*tab);
        }
        DrawItem::BarPill { at, width, .. } => boxes.push(Bounds {
            at: *at,
            width: *width,
            height: PILL_HEIGHT,
        }),
    }
}

fn push_outline(points: &[Point], boxes: &mut Vec<Bounds>) {
    for (index, &from) in points.iter().enumerate() {
        let to = points[(index + 1) % points.len()];
        push_edge(from, to, 0.0, boxes);
    }
}

/// Boxes along one straight edge, short enough that a slope does not fill the room beside it.
fn push_edge(from: Point, to: Point, thickness: f64, boxes: &mut Vec<Bounds>) {
    let pieces = if (to.y - from.y).abs() < 1e-9 {
        1.0
    } else {
        ((to.x - from.x).abs() / PIECE).ceil().max(1.0)
    };
    let at = |step: f64| Point {
        x: from.x + (to.x - from.x) * step / pieces,
        y: from.y + (to.y - from.y) * step / pieces,
    };
    for index in 0..pieces as usize {
        let mut bounds = box_between(at(index as f64), at(index as f64 + 1.0));
        bounds.at.x -= thickness / 2.0;
        bounds.at.y -= thickness / 2.0;
        bounds.width += thickness;
        bounds.height += thickness;
        boxes.push(bounds);
    }
}

/// A path as straight pieces.
fn flatten(start: Point, segments: &[Segment]) -> Vec<Point> {
    let mut points = vec![start];
    for segment in segments {
        let from = points[points.len() - 1];
        match *segment {
            Segment::Line(end) => points.push(end),
            Segment::Quad(control, end) => {
                // The same curve as a cubic with its controls two thirds of the way.
                let toward = |a: Point| Point {
                    x: a.x + (control.x - a.x) * 2.0 / 3.0,
                    y: a.y + (control.y - a.y) * 2.0 / 3.0,
                };
                let curve = [from, toward(from), toward(end), end];
                points.extend(
                    (1..=CURVE_PIECES)
                        .map(|step| cubic(curve, f64::from(step) / f64::from(CURVE_PIECES))),
                );
            }
        }
    }
    points
}

/// The point of a cubic curve at `t` from 0 to 1.
pub(crate) fn cubic(points: [Point; 4], t: f64) -> Point {
    let u = 1.0 - t;
    let weights = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
    let mut point = Point { x: 0.0, y: 0.0 };
    for (control, weight) in points.iter().zip(weights) {
        point.x += control.x * weight;
        point.y += control.y * weight;
    }
    point
}

/// The ink of a glyph; None for one without a known box.
pub(crate) fn glyph_bounds(origin: Point, codepoint: char, em: f64) -> Option<Bounds> {
    let scale = em / crate::bravura::EM;
    let [left, top, right, bottom] = GLYPH_BOXES.iter().find(|entry| entry.0 == codepoint)?.1;
    Some(Bounds {
        at: Point {
            x: origin.x + left * scale,
            y: origin.y + top * scale,
        },
        width: (right - left) * scale,
        height: (bottom - top) * scale,
    })
}

/// The estimated box of a text.
pub(crate) fn text_bounds(at: Point, role: TextRole, value: &str, size: f64) -> Bounds {
    let width = text_width(role, value, size);
    let left = match role {
        TextRole::Fret | TextRole::SectionLetter | TextRole::Label => at.x - width / 2.0,
        TextRole::BarNumber
        | TextRole::SectionName
        | TextRole::Tempo
        | TextRole::Italic
        | TextRole::BoldItalic
        | TextRole::Chord => at.x,
    };
    Bounds {
        at: Point {
            x: left,
            y: at.y - ASCENT * size,
        },
        width,
        height: (ASCENT + DESCENT) * size,
    }
}
