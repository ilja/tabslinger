//! The arc, slide line or bend that leads from a grace note to the next note.

use tabslinger_core::{Address, GraceTransition};

use crate::beat_spacing::mask_width;
use crate::curves::{arrow_head, tapered};
use crate::draw_item::{DrawItem, Point, Segment};
use crate::grace::{
    ACCIDENTAL_GAP, GraceHead, GraceInk, HALF_HEAD, LINE_THICKNESS, MainNote, SCALE, TAB_SCALE,
};
use crate::metrics::string_y;
use crate::techniques::line;

/// Where a transition goes: the next note on the staff and on the tab.
#[derive(Clone, Copy)]
pub(super) struct Target {
    head: Point,
    /// The left of the head with its accidental.
    head_left: f64,
    /// Where a slur ends under it.
    slur_y: f64,
    number: Point,
    number_left: f64,
}

impl Target {
    /// The same target at its heights, cut off at `x` on both staves.
    pub(super) fn stopped_at(self, x: f64) -> Target {
        Target {
            head: Point { x, ..self.head },
            head_left: x + 0.15,
            number: Point { x, ..self.number },
            number_left: x,
            ..self
        }
    }
}

pub(super) fn grace_target(next: &GraceHead, centre: Point) -> Target {
    let sign = next
        .accidental
        .map_or(0.0, |glyph| glyph.ink_width * SCALE + ACCIDENTAL_GAP);
    Target {
        head: centre,
        head_left: centre.x - HALF_HEAD - sign,
        slur_y: centre.y + 0.75,
        number: Point {
            x: centre.x,
            y: string_y(next.note.string.get()),
        },
        number_left: centre.x - mask_width(next.note.fret) * TAB_SCALE / 2.0,
    }
}

/// The beat's note on `string`, or its nearest one.
pub(super) fn main_target(main: &[MainNote], string: u8, x: f64) -> Option<Target> {
    let note = main
        .iter()
        .min_by_key(|note| note.string.abs_diff(string))?;
    Some(Target {
        head: note.head,
        head_left: note.head_left,
        slur_y: note.slur_y,
        number: Point {
            x,
            y: string_y(note.string),
        },
        number_left: x - mask_width(note.fret) / 2.0,
    })
}

pub(super) fn transition(
    head: &GraceHead,
    centre: Point,
    kind: GraceTransition,
    target: Target,
    address: Option<Address>,
    ink: &mut GraceInk,
) {
    let y = string_y(head.note.string.get());
    let start = centre.x + mask_width(head.note.fret) * TAB_SCALE / 2.0;
    let rises = target.number.y < y || target.head.y < centre.y;
    match kind {
        GraceTransition::Slide => {
            let climb = if rises { 0.3 } else { -0.3 };
            ink.tab.push(line(
                Point {
                    x: start + 0.1,
                    y: y + climb,
                },
                Point {
                    x: target.number_left - 0.1,
                    y: target.number.y - climb,
                },
                LINE_THICKNESS,
                None,
                address,
            ));
            ink.staff.push(line(
                Point {
                    x: centre.x + HALF_HEAD + 0.15,
                    y: centre.y,
                },
                Point {
                    x: target.head_left - 0.15,
                    y: target.head.y,
                },
                LINE_THICKNESS,
                None,
                address,
            ));
            return;
        }
        GraceTransition::Legato => ink.tab.push(DrawItem::Polygon {
            points: tapered(
                // Over the numbers, so that the arc keeps its width between close ones.
                Point {
                    x: centre.x + 0.2,
                    y: y - 0.75,
                },
                Point {
                    x: target.number.x - 0.3,
                    y: target.number.y - 0.85,
                },
                0.4,
                0.08,
                0.18,
            ),
            address,
        }),
        GraceTransition::Bend => {
            let tip = Point {
                x: target.number_left - 0.3,
                y: y - 1.6,
            };
            ink.tab.push(DrawItem::Stroke {
                start: Point { x: start + 0.05, y },
                segments: vec![Segment::Quad(
                    Point { x: tip.x, y },
                    Point {
                        x: tip.x,
                        y: tip.y + 0.5,
                    },
                )],
                thickness: LINE_THICKNESS,
                dash: None,
                address,
            });
            ink.tab.push(DrawItem::Polygon {
                points: arrow_head(tip, true),
                address,
            });
        }
    }
    // Stems are up, so the slur runs under the heads.
    ink.staff.push(DrawItem::Polygon {
        points: tapered(
            Point {
                x: centre.x,
                y: centre.y + 0.6,
            },
            Point {
                x: target.head.x,
                y: target.slur_y,
            },
            -0.5,
            0.08,
            0.18,
        ),
        address,
    });
}
