//! Slide lines on both staves: between two notes, and into or out of one.

use tabslinger_core::{Fret, Note, SlideIn, SlideOut};

use crate::draw_item::{DrawItem, Point};
use crate::metrics::string_y;
use crate::notation::HeadLayout;
use crate::techniques::links::{Link, NoteAt};
use crate::techniques::{Ink, PlacedBeat, System, line};

const THICKNESS: f64 = 0.16;
/// Half the height a tab slide line climbs.
const TAB_RISE: f64 = 0.45;
/// Gap between a slide line and a fret number or notehead.
const GAP: f64 = 0.25;
/// Length of a slide into or out of a note, and the height it climbs.
const STUB_RUN: f64 = 1.2;
const STUB_RISE: f64 = 0.9;
/// How far a line runs when its other note is on another system.
const HALF_LINE: f64 = 2.0;

pub(crate) fn draw(system: &System<'_>, links: &[Link], ink: &mut Ink) {
    let own = links.iter().filter(|link| link.voice == system.voice);
    for link in own.filter(|link| link.kind.is_slide()) {
        tab_line(system, link, ink);
        staff_line(system, link, ink);
    }
    for beat in &system.beats {
        for note in beat.notes() {
            stubs(beat, note, ink);
        }
    }
}

/// -1 for a line that climbs the page to a higher fret, 1 for one that falls.
fn slope(from: Fret, to: Fret) -> f64 {
    match (from, to) {
        (Fret::Number(before), Fret::Number(after)) if after < before => 1.0,
        _ => -1.0,
    }
}

fn tab_line(system: &System<'_>, link: &Link, ink: &mut Ink) {
    let beat = |note: NoteAt| system.beat(note.bar, note.beat);
    let start = |from: &PlacedBeat<'_>| from.right_edge() + GAP;
    let stop = |to: &PlacedBeat<'_>| to.left_edge() - GAP;
    let (from, to) = match (beat(link.from), beat(link.to)) {
        (Some(from), Some(to)) => (start(from), stop(to)),
        (Some(from), None) => {
            let from = start(from);
            (from, (from + HALF_LINE).min(system.right))
        }
        (None, Some(to)) => (stop(to) - HALF_LINE, stop(to)),
        (None, None) => return,
    };
    let y = string_y(link.from.string);
    let rise = slope(link.from.fret, link.to.fret) * TAB_RISE;
    let address = system
        .beat(link.from.bar, link.from.beat)
        .and_then(|beat| beat.note_address(link.from.string));
    ink.tab.push(line(
        Point {
            x: from,
            y: y - rise,
        },
        Point { x: to, y: y + rise },
        THICKNESS,
        None,
        address,
    ));
}

/// The left and right edges of a notehead with its accidental, and its height.
fn head_edges(beat: &PlacedBeat<'_>, head: &HeadLayout) -> (f64, f64, f64) {
    let left = head
        .accidental
        .map_or(head.pen_x, |sign| sign.pen_x.min(head.pen_x));
    let right = head.pen_x + head.glyph.glyph.ink_width;
    (beat.x + left, beat.x + right, head.y)
}

fn staff_line(system: &System<'_>, link: &Link, ink: &mut Ink) {
    let head = |note: NoteAt| {
        let beat = system.beat(note.bar, note.beat)?;
        Some(head_edges(beat, beat.head(note.string)?))
    };
    let (from, to) = match (head(link.from), head(link.to)) {
        (Some(from), Some(to)) => {
            // Level heads still get a line that tilts the way the fret goes.
            let tilt = if (from.2 - to.2).abs() < 0.25 {
                slope(link.from.fret, link.to.fret) * 0.25
            } else {
                0.0
            };
            (
                Point {
                    x: from.1 + GAP,
                    y: from.2 - tilt,
                },
                Point {
                    x: to.0 - GAP,
                    y: to.2 + tilt,
                },
            )
        }
        (Some(from), None) => {
            let x = from.1 + GAP;
            let end = (x + HALF_LINE).min(system.right);
            let rise = slope(link.from.fret, link.to.fret) * TAB_RISE;
            (
                Point { x, y: from.2 },
                Point {
                    x: end,
                    y: from.2 + rise,
                },
            )
        }
        (None, Some(to)) => {
            let x = to.0 - GAP;
            let rise = slope(link.from.fret, link.to.fret) * TAB_RISE;
            (
                Point {
                    x: x - HALF_LINE,
                    y: to.2 - rise,
                },
                Point { x, y: to.2 },
            )
        }
        (None, None) => return,
    };
    let address = system
        .beat(link.from.bar, link.from.beat)
        .and_then(|beat| beat.note_address(link.from.string));
    ink.staff.push(line(from, to, THICKNESS, None, address));
}

/// The short lines of a slide into or out of one note, on both staves.
fn stubs(beat: &PlacedBeat<'_>, note: Note, ink: &mut Ink) {
    // Rise is negative up the page.
    let before = note.marks.slide_in.map(|slide| match slide {
        SlideIn::Below => -STUB_RISE,
        SlideIn::Above => STUB_RISE,
    });
    let after = match note.marks.slide_out {
        Some(SlideOut::Up) => Some(-STUB_RISE),
        Some(SlideOut::Down) => Some(STUB_RISE),
        Some(SlideOut::Shift | SlideOut::Legato) | None => None,
    };
    if before.is_none() && after.is_none() {
        return;
    }
    let address = beat.note_address(note.string);
    let y = string_y(note.string);
    let (start, end) = (beat.right_edge() + GAP, beat.left_edge() - GAP);
    let head = beat.head(note.string).map(|head| head_edges(beat, head));
    if let Some(rise) = before {
        let into = |end_x: f64, y: f64, out: &mut Vec<DrawItem>| {
            out.push(line(
                Point {
                    x: end_x - STUB_RUN,
                    y: y - rise / 2.0,
                },
                Point {
                    x: end_x,
                    y: y + rise / 2.0,
                },
                THICKNESS,
                None,
                address,
            ));
        };
        into(end, y, &mut ink.tab);
        if let Some((left, _, head_y)) = head {
            into(left - GAP, head_y, &mut ink.staff);
        }
    }
    if let Some(rise) = after {
        let out_of = |start_x: f64, y: f64, out: &mut Vec<DrawItem>| {
            out.push(line(
                Point {
                    x: start_x,
                    y: y - rise / 2.0,
                },
                Point {
                    x: start_x + STUB_RUN,
                    y: y + rise / 2.0,
                },
                THICKNESS,
                None,
                address,
            ));
        };
        out_of(start, y, &mut ink.tab);
        if let Some((_, right, head_y)) = head {
            out_of(right + GAP, head_y, &mut ink.staff);
        }
    }
}
