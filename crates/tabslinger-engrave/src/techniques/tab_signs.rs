//! What stands beside the fret numbers: ghost parentheses, harmonic brackets, trill and touched
//! frets, and strum arrows.

use tabslinger_core::{Fret, Harmonic, Note, Strum};

use crate::beat_spacing::mask_width;
use crate::curves::{arrow_head, tapered};
use crate::draw_item::{DrawItem, Point, Segment, TextRole};
use crate::metrics::{MASK_HEIGHT, string_y};
use crate::techniques::{Ink, PlacedBeat, line, text};
use crate::text_width::text_width;

/// Width of one angle bracket or parenthesis with its gap.
const SIGN: f64 = 0.55;
/// Size of a second fret number.
const SECOND_SIZE: f64 = 1.3;
/// Room before a second fret number.
const SECOND_GAP: f64 = 0.3;
/// Room between the arrow and the numbers it strums.
const STRUM_GAP: f64 = 0.75;

pub(crate) fn draw(beat: &PlacedBeat<'_>, ink: &mut Ink) {
    for note in beat.notes() {
        note_signs(beat, note, ink);
    }
    if let Some(strum) = beat.data.marks.strum {
        strum_arrow(beat, strum, ink);
    }
}

/// The angle brackets and parentheses a note's number stands in.
struct Around {
    brackets: bool,
    ghost: bool,
}

impl Around {
    fn of(note: Note) -> Self {
        Self {
            brackets: matches!(
                note.marks.harmonic,
                Some(Harmonic::Natural | Harmonic::Pinch | Harmonic::Semi | Harmonic::Feedback)
            ),
            ghost: note.marks.ghost,
        }
    }

    fn width(&self) -> f64 {
        SIGN * f64::from(u8::from(self.brackets) + u8::from(self.ghost))
    }
}

/// How far a note's signs reach left and right of its number.
pub(crate) fn sign_room(note: Note) -> (f64, f64) {
    let around = Around::of(note).width();
    let second = second_fret(note).map_or(0.0, |value| SECOND_GAP + second_width(&value));
    (around, around + second)
}

fn second_width(value: &str) -> f64 {
    text_width(TextRole::Label, value, SECOND_SIZE)
}

fn note_signs(beat: &PlacedBeat<'_>, note: Note, ink: &mut Ink) {
    let y = string_y(note.string);
    let address = beat.note_address(note.string);
    let half = mask_width(note.fret) / 2.0;
    let x = beat.number_x(note.string);
    let mut left = x - half;
    let mut right = x + half;
    let around = Around::of(note);
    if around.brackets {
        ink.tab.push(angle(left - 0.05, y, -1.0, address));
        ink.tab.push(angle(right + 0.05, y, 1.0, address));
        left -= SIGN;
        right += SIGN;
    }
    if around.ghost {
        ink.tab.push(parenthesis(left, y, -1.0, address));
        ink.tab.push(parenthesis(right, y, 1.0, address));
        left -= SIGN;
        right += SIGN;
    }
    if around.width() > 0.0 {
        ink.masks.push(paper(left, y, right - left));
    }
    if let Some(value) = second_fret(note) {
        let width = second_width(&value);
        let x = right + SECOND_GAP + width / 2.0;
        ink.masks.push(paper(right + 0.2, y, width + 0.2));
        ink.tab.push(text(
            x,
            y + 0.47,
            TextRole::Label,
            &value,
            SECOND_SIZE,
            address,
        ));
    }
}

/// The fret a trill alternates with, or the one a harmonic is touched at.
fn second_fret(note: Note) -> Option<String> {
    if let Some(trill) = note.marks.trill {
        return Some(format!("({})", trill.fret.get()));
    }
    match note.marks.harmonic? {
        Harmonic::Artificial { touch } => match note.fret {
            Fret::Number(fret) => Some(format!("<{}>", u32::from(fret) + u32::from(touch.get()))),
            Fret::Muted => None,
        },
        Harmonic::Tapped { fret } => Some(format!("<{}>", fret.get())),
        _ => None,
    }
}

fn paper(left: f64, y: f64, width: f64) -> DrawItem {
    DrawItem::Rect {
        at: Point {
            x: left,
            y: y - MASK_HEIGHT / 2.0,
        },
        width,
        height: MASK_HEIGHT,
        address: None,
    }
}

/// One angle bracket beside `x`; `side` is -1 left of the number, 1 right of it.
fn angle(x: f64, y: f64, side: f64, address: Option<tabslinger_core::Address>) -> DrawItem {
    DrawItem::Stroke {
        start: Point { x, y: y - 0.65 },
        segments: vec![
            Segment::Line(Point {
                x: x + side * 0.48,
                y,
            }),
            Segment::Line(Point { x, y: y + 0.65 }),
        ],
        thickness: 0.14,
        dash: None,
        address,
    }
}

fn parenthesis(x: f64, y: f64, side: f64, address: Option<tabslinger_core::Address>) -> DrawItem {
    let start = x + side * 0.05;
    DrawItem::Polygon {
        // A positive bulge on a line that runs down goes right.
        points: tapered(
            Point {
                x: start,
                y: y - 0.75,
            },
            Point {
                x: start,
                y: y + 0.75,
            },
            side * 0.38,
            0.06,
            0.18,
        ),
        address,
    }
}

/// The arrow left of the numbers across the struck strings. A down stroke runs from the low
/// strings to the high ones, so its arrow points up the tab.
fn strum_arrow(beat: &PlacedBeat<'_>, strum: Strum, ink: &mut Ink) {
    let notes = beat.notes();
    let (Some(first), Some(last)) = (notes.first(), notes.last()) else {
        return;
    };
    let top = string_y(first.string) - 0.75;
    let bottom = string_y(last.string) + 0.75;
    let x = beat.x - beat.half_mask() - STRUM_GAP;
    let upward = strum == Strum::Down;
    let (tip, tail) = if upward { (top, bottom) } else { (bottom, top) };
    let neck = tip + if upward { 0.7 } else { -0.7 };
    let address = Some(beat.address());
    ink.tab.push(line(
        Point { x, y: tail },
        Point { x, y: neck },
        0.18,
        None,
        address,
    ));
    ink.tab.push(DrawItem::Polygon {
        points: arrow_head(Point { x, y: tip }, upward),
        address,
    });
}
