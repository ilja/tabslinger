//! The fixed ink of a system: staff and string lines, barlines and clefs.

use tabslinger_core::Address;

use crate::bravura;
use crate::draw_item::{DrawItem, LineRole, Point};
use crate::frame::SystemFrame;
use crate::metrics::{
    BAR_THICKNESS, BOTTOM, STAFF_BOTTOM, STRING_COUNT, STRING_THICKNESS, T, TOP, string_y,
};

/// Number of staff lines above the tab.
const STAFF_LINES: u8 = 5;
/// Distance from the system's left edge to the tab clef pen x.
const CLEF_LEFT_PAD: f64 = 2.5;
/// Ink centre of the tab clef from its pen position.
const CLEF_INK_CENTER: f64 = 0.810;
/// Distance from the system's left edge to the guitar clef pen x.
const GUITAR_CLEF_LEFT_PAD: f64 = 1.125;
/// Baseline of the guitar clef, three spaces below the staff top.
const GUITAR_CLEF_BASELINE: f64 = T + 3.0;

/// The five staff rules of the notation staff.
pub(crate) fn staff_lines(left: f64, right: f64) -> Vec<DrawItem> {
    (0..STAFF_LINES)
        .map(|line| {
            let y = T + f64::from(line);
            rule(
                left,
                right,
                y,
                LineRole::Staff,
                bravura::STAFF_LINE_THICKNESS,
            )
        })
        .collect()
}

/// The six string rules of the tab.
pub(crate) fn string_lines(left: f64, right: f64) -> Vec<DrawItem> {
    (1..=STRING_COUNT)
        .map(|string| {
            rule(
                left,
                right,
                string_y(string),
                LineRole::String,
                STRING_THICKNESS,
            )
        })
        .collect()
}

/// Move the ends of a barline to the frame's staves.
pub(crate) fn stretch(barline: &mut DrawItem, frame: &SystemFrame) {
    if let DrawItem::Line { from, to, .. } = barline {
        for end in [from, to] {
            end.y += if end.y < TOP {
                frame.staff_shift()
            } else {
                frame.tab_shift()
            };
        }
    }
}

/// The one barline that joins the two staves at the left edge.
pub(crate) fn opening_barline(x: f64, address: Option<Address>) -> DrawItem {
    barline(x, T, BOTTOM, address)
}

/// The barline that closes a bar: one segment on each staff.
pub(crate) fn closing_barline(x: f64, address: Option<Address>) -> [DrawItem; 2] {
    [
        barline(x, T, STAFF_BOTTOM, address),
        barline(x, TOP, BOTTOM, address),
    ]
}

pub(crate) fn guitar_clef(left: f64) -> DrawItem {
    DrawItem::Glyph {
        origin: Point {
            x: left + GUITAR_CLEF_LEFT_PAD,
            y: GUITAR_CLEF_BASELINE,
        },
        codepoint: bravura::G_CLEF_8VB.codepoint,
        em: bravura::EM,
        address: None,
    }
}

pub(crate) fn tab_clef(left: f64) -> DrawItem {
    DrawItem::Glyph {
        origin: Point {
            x: left + CLEF_LEFT_PAD - CLEF_INK_CENTER,
            y: (TOP + BOTTOM) / 2.0,
        },
        codepoint: bravura::TAB_CLEF.codepoint,
        em: bravura::EM,
        address: None,
    }
}

fn rule(left: f64, right: f64, y: f64, role: LineRole, thickness: f64) -> DrawItem {
    DrawItem::Line {
        from: Point { x: left, y },
        to: Point { x: right, y },
        role,
        thickness,
        address: None,
    }
}

fn barline(x: f64, from_y: f64, to_y: f64, address: Option<Address>) -> DrawItem {
    DrawItem::Line {
        from: Point { x, y: from_y },
        to: Point { x, y: to_y },
        role: LineRole::Barline,
        thickness: BAR_THICKNESS,
        address,
    }
}
