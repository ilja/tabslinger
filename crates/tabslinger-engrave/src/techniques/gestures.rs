//! The arpeggio's wavy arrow, the line of a pick scrape and the wah signs.

use tabslinger_core::{Strum, Wah};

use crate::beat_spacing::mask_width;
use crate::curves::arrow_head;
use crate::draw_item::{DrawItem, Point, Segment, TextRole};
use crate::metrics::{MASK_HEIGHT, string_y};
use crate::stacking::{Mark, MarkClass};
use crate::techniques::{Ink, PlacedBeat, System, line, tab_signs, text};
use crate::text_width::text_width;

/// Room the wavy arrow takes left of what it stands by.
pub(crate) const ARPEGGIO_ROOM: f64 = 1.3;
/// Room of a scrape's line after its note.
pub(crate) const SCRAPE_ROOM: f64 = 3.2;

/// Distance of the arrow's middle from what it stands by.
const ARPEGGIO_GAP: f64 = 0.65;
const ARROW: f64 = 0.7;
/// Length and depth of one wave.
const WAVE: f64 = 0.7;
const DEPTH: f64 = 0.3;
const WAVE_THICKNESS: f64 = 0.16;
/// How far a scrape's line falls or rises.
const SCRAPE_SLOPE: f64 = 1.3;
const LABEL_SIZE: f64 = 1.2;
const LABEL_BOX: f64 = 1.2;
const DESCENT: f64 = 0.25;
/// Width and height of the wah's "o" and "+".
const SIGN: f64 = 0.95;
const SIGN_THICKNESS: f64 = 0.16;

pub(crate) fn draw(system: &System<'_>, beat: &PlacedBeat<'_>, ink: &mut Ink) {
    arpeggio(beat, ink);
    scrape(system, beat, ink);
    if let Some(wah) = beat.data.marks.wah
        && !said_below(system, beat, |marks| marks.wah.is_some())
    {
        ink.marks.push(wah_mark(system, beat, wah));
    }
}

/// True when a lower voice says the same kind of thing at the beat's instant.
pub(crate) fn said_below(
    system: &System<'_>,
    beat: &PlacedBeat<'_>,
    says: impl Fn(&tabslinger_core::BeatMarks) -> bool,
) -> bool {
    let voices = &system.bars[beat.bar].voices;
    let pos = voices[beat.voice].starts()[beat.beat];
    voices[..beat.voice].iter().any(|voice| {
        voice
            .beat_at(pos)
            .is_some_and(|other| says(&voice.beats[other].marks))
    })
}

/// A wavy line along `from .. to` with waves across it, as `segments` of one stroke.
fn waves(from: Point, to: Point) -> Vec<Segment> {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let length = dx.hypot(dy);
    let count = (length / (WAVE / 2.0)).round().max(2.0);
    // Across the line.
    let (nx, ny) = (-dy / length, dx / length);
    let at = |share: f64, off: f64| Point {
        x: from.x + dx * share + nx * off,
        y: from.y + dy * share + ny * off,
    };
    (0..count as u32)
        .map(|half| {
            let start = f64::from(half) / count;
            let side = if half % 2 == 0 { DEPTH } else { -DEPTH };
            Segment::Quad(at(start + 0.5 / count, side), at(start + 1.0 / count, 0.0))
        })
        .collect()
}

/// The arrow of an arpeggio over `top .. bottom` at `x`. A down roll runs from the low strings
/// to the high ones, so its arrow points up, as a strum's does.
fn wavy_arrow(
    x: f64,
    (top, bottom): (f64, f64),
    direction: Strum,
    beat: &PlacedBeat<'_>,
) -> [DrawItem; 2] {
    let upward = direction == Strum::Down;
    let (tip, tail) = if upward { (top, bottom) } else { (bottom, top) };
    let neck = tip + if upward { ARROW } else { -ARROW };
    let address = Some(beat.address());
    let start = Point { x, y: tail };
    [
        DrawItem::Stroke {
            start,
            segments: waves(start, Point { x, y: neck }),
            thickness: WAVE_THICKNESS,
            dash: None,
            address,
        },
        DrawItem::Polygon {
            points: arrow_head(Point { x, y: tip }, upward),
            address,
        },
    ]
}

/// The arrow left of the chord on the tab and on the staff.
fn arpeggio(beat: &PlacedBeat<'_>, ink: &mut Ink) {
    let Some(arpeggio) = beat.data.marks.arpeggio else {
        return;
    };
    let notes = beat.notes();
    let (Some(first), Some(last)) = (notes.first(), notes.last()) else {
        return;
    };
    let signs = notes
        .iter()
        .map(|&note| tab_signs::sign_room(note).0)
        .fold(0.0, f64::max);
    let x = beat.x - beat.half_mask() - signs - ARPEGGIO_GAP;
    // At least two strings tall, so that a single note keeps a visible arrow.
    let span = (string_y(first.string) - 0.9, string_y(last.string) + 0.9);
    ink.tab
        .extend(wavy_arrow(x, span, arpeggio.direction, beat));
    let Some(prepared) = beat.prepared else {
        return;
    };
    let heads = &prepared.heads;
    let left = heads
        .iter()
        .map(|head| {
            head.accidental
                .map_or(head.pen_x, |sign| sign.pen_x.min(head.pen_x))
        })
        .fold(f64::INFINITY, f64::min);
    let ys = heads.iter().map(|head| head.y);
    let (top, bottom) = ys.fold((f64::INFINITY, f64::NEG_INFINITY), |(top, bottom), y| {
        (top.min(y), bottom.max(y))
    });
    if left.is_finite() {
        let x = beat.x + left - ARPEGGIO_GAP;
        ink.staff.extend(wavy_arrow(
            x,
            (top - 0.9, bottom + 0.9),
            arpeggio.direction,
            beat,
        ));
    }
}

/// A wavy line that falls or rises from the muted note toward the next column, and "P.S."
fn scrape(system: &System<'_>, beat: &PlacedBeat<'_>, ink: &mut Ink) {
    let mut scraped = beat
        .notes()
        .into_iter()
        .filter_map(|note| Some((note, note.marks.pick_scrape?)))
        .peekable();
    if scraped.peek().is_none() {
        return;
    }
    let reach = system.next_column(beat.x).unwrap_or(system.right) - 0.3;
    for (note, direction) in scraped {
        let fall = if direction == Strum::Down {
            SCRAPE_SLOPE
        } else {
            -SCRAPE_SLOPE
        };
        let address = beat.note_address(note.string);
        let stroke = |from: Point, to: Point| DrawItem::Stroke {
            start: from,
            segments: waves(from, to),
            thickness: WAVE_THICKNESS,
            dash: None,
            address,
        };
        // Past the number, clear of the line above and below it.
        let start = beat.number_x(note.string) + mask_width(note.fret) / 2.0 + 0.2;
        let end = reach.max(start + 1.4);
        let y = string_y(note.string) - fall.signum() * MASK_HEIGHT / 4.0;
        ink.tab.push(stroke(
            Point { x: start, y },
            Point {
                x: end,
                y: y + fall,
            },
        ));
        if let Some(head) = beat.head(note.string) {
            let start = beat.x + head.pen_x + 1.6;
            let end = reach.max(start + 1.4);
            ink.staff.push(stroke(
                Point {
                    x: start,
                    y: head.y,
                },
                Point {
                    x: end,
                    y: head.y + fall,
                },
            ));
        }
    }
    let width = text_width(TextRole::Italic, "P.S.", LABEL_SIZE);
    let left = system.fit(beat.x - width / 2.0, width);
    let address = Some(beat.address());
    ink.marks.push(Mark {
        class: MarkClass::Attack,
        left,
        right: left + width,
        height: LABEL_BOX,
        bar: beat.bar,
        beat: beat.beat,
        draw: Box::new(move |bottom| {
            vec![text(
                left + width / 2.0,
                bottom - DESCENT,
                TextRole::Italic,
                "P.S.",
                LABEL_SIZE,
                address,
            )]
        }),
    });
}

/// "o", "+" or "wah off" over the tab.
fn wah_mark(system: &System<'_>, beat: &PlacedBeat<'_>, wah: Wah) -> Mark {
    let off = "wah off";
    let width = match wah {
        Wah::Off => text_width(TextRole::Italic, off, LABEL_SIZE),
        Wah::Open | Wah::Closed => SIGN,
    };
    let left = system.fit(beat.x - width / 2.0, width);
    let address = Some(beat.address());
    Mark {
        class: MarkClass::Wah,
        left,
        right: left + width,
        height: LABEL_BOX,
        bar: beat.bar,
        beat: beat.beat,
        draw: Box::new(move |bottom| {
            let (x, y) = (left + width / 2.0, bottom - LABEL_BOX / 2.0);
            let half = (SIGN - SIGN_THICKNESS) / 2.0;
            match wah {
                Wah::Off => vec![text(
                    x,
                    bottom - DESCENT,
                    TextRole::Italic,
                    off,
                    LABEL_SIZE,
                    address,
                )],
                Wah::Closed => vec![
                    line(
                        Point { x: x - half, y },
                        Point { x: x + half, y },
                        SIGN_THICKNESS,
                        None,
                        address,
                    ),
                    line(
                        Point { x, y: y - half },
                        Point { x, y: y + half },
                        SIGN_THICKNESS,
                        None,
                        address,
                    ),
                ],
                Wah::Open => {
                    let at = |dx: f64, dy: f64| Point {
                        x: x + dx * half,
                        y: y + dy * half,
                    };
                    vec![DrawItem::Stroke {
                        start: at(0.0, -1.0),
                        segments: vec![
                            Segment::Quad(at(1.0, -1.0), at(1.0, 0.0)),
                            Segment::Quad(at(1.0, 1.0), at(0.0, 1.0)),
                            Segment::Quad(at(-1.0, 1.0), at(-1.0, 0.0)),
                            Segment::Quad(at(-1.0, -1.0), at(0.0, -1.0)),
                        ],
                        thickness: SIGN_THICKNESS,
                        dash: None,
                        address,
                    }]
                }
            }
        }),
    }
}

#[cfg(test)]
mod tests;
