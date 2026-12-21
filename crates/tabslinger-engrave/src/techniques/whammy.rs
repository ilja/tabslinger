//! The line graph of a whammy bar move over the tab.

use tabslinger_core::CurvePoint;

use crate::draw_item::{DrawItem, Point, Segment, TextRole};
use crate::stacking::{Mark, MarkClass};
use crate::techniques::bends::tones;
use crate::techniques::{Ink, PlacedBeat, System, text};
use crate::text_width::text_width;

const THICKNESS: f64 = 0.17;
const LABEL_SIZE: f64 = 1.1;
/// Room for a label above or below the graph.
const LABEL_ROOM: f64 = 1.1;
const PAD: f64 = 0.15;
/// Least and most height of the graph.
const MIN_GRAPH: f64 = 1.2;
const MAX_GRAPH: f64 = 2.4;
/// Least width of a graph, and the room before the next column.
const MIN_RUN: f64 = 3.5;
const END_GAP: f64 = 1.2;
/// Room the box keeps beside the line; narrow, so that neighbouring graphs stay on one line.
const SIDE: f64 = 0.1;

struct Graph {
    start: f64,
    end: f64,
    points: Vec<CurvePoint>,
    per_quarter_tone: f64,
}

impl Graph {
    fn at(&self, zero: f64, point: CurvePoint) -> Point {
        Point {
            x: self.start + (self.end - self.start) * f64::from(point.time) / 12.0,
            y: zero - f64::from(point.quarter_tones) * self.per_quarter_tone,
        }
    }
}

/// The graphs of a system share the line of the unbent pitch, so that their depths compare.
pub(crate) fn draw(system: &System<'_>, ink: &mut Ink) {
    let deepest = system
        .beats
        .iter()
        .filter_map(|beat| beat.data.marks.whammy)
        .map(|curve| {
            let (lowest, highest) = range_of(curve.points());
            graph_height(highest - lowest) * -lowest / (highest - lowest).max(1.0)
                + if lowest < 0.0 { LABEL_ROOM } else { PAD }
        })
        .fold(PAD, f64::max);
    for beat in &system.beats {
        graph_mark(system, beat, deepest, ink);
    }
}

/// The lowest and highest pitch of a curve, never past zero.
fn range_of(points: &[CurvePoint]) -> (f64, f64) {
    points.iter().fold((0.0, 0.0), |(lowest, highest), point| {
        let value = f64::from(point.quarter_tones);
        (value.min(lowest), value.max(highest))
    })
}

fn graph_height(span: f64) -> f64 {
    (span * 0.25).clamp(MIN_GRAPH, MAX_GRAPH)
}

fn graph_mark(system: &System<'_>, beat: &PlacedBeat<'_>, below: f64, ink: &mut Ink) {
    let Some(curve) = beat.data.marks.whammy else {
        return;
    };
    let points = curve.points().to_vec();
    let (lowest, highest) = range_of(&points);
    let span = highest - lowest;
    if span == 0.0 {
        return;
    }
    let start = beat.x - 0.4;
    let graph = Graph {
        start,
        end: (beat.end - END_GAP)
            .max(start + MIN_RUN)
            .min(system.right - 0.8),
        points,
        per_quarter_tone: graph_height(span) / span,
    };
    let above = highest * graph.per_quarter_tone + if highest > 0.0 { LABEL_ROOM } else { PAD };
    let height = above + below;
    let address = beat
        .notes()
        .first()
        .and_then(|note| beat.note_address(note.string));
    ink.marks.push(Mark {
        class: MarkClass::Whammy,
        left: graph.start - SIDE,
        right: graph.end + SIDE,
        height,
        bar: beat.bar,
        beat: beat.beat,
        draw: Box::new(move |bottom| items(&graph, bottom - below, address)),
    });
}

fn items(graph: &Graph, zero: f64, address: Option<tabslinger_core::Address>) -> Vec<DrawItem> {
    let mut items = vec![DrawItem::Stroke {
        start: graph.at(zero, graph.points[0]),
        segments: graph.points[1..]
            .iter()
            .map(|&point| Segment::Line(graph.at(zero, point)))
            .collect(),
        thickness: THICKNESS,
        dash: None,
        address,
    }];
    let mut written = 0;
    for &point in &graph.points {
        // A value that holds is written once.
        if point.quarter_tones != 0 && point.quarter_tones != written {
            let place = graph.at(zero, point);
            let baseline = if point.quarter_tones > 0 {
                place.y - 0.35
            } else {
                place.y + 1.05
            };
            let value = tones(point.quarter_tones);
            // A value at either end of the graph stays over it.
            let half = text_width(TextRole::BoldItalic, &value, LABEL_SIZE) / 2.0;
            let x = place.x.clamp(graph.start + half, graph.end - half);
            items.push(text(
                x,
                baseline,
                TextRole::BoldItalic,
                &value,
                LABEL_SIZE,
                address,
            ));
        }
        written = point.quarter_tones;
    }
    items
}
