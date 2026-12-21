//! What a beat carries above the staff: its fermata, chord name and text.

use crate::bravura;
use crate::draw_item::{DrawItem, Point, TextRole};
use crate::ink::glyph_bounds;
use crate::stacking::{Mark, MarkClass};
use crate::techniques::{INSET, Ink, PlacedBeat, System};
use crate::text_width::text_width;

const FERMATA: char = '\u{E4C0}';
const CHORD_SIZE: f64 = 1.6;
const TEXT_SIZE: f64 = 1.35;
/// The room under a line's baseline, as a share of its size.
const DESCENT: f64 = 0.22;
/// Room a line of words keeps free after its end, so that two never read as one.
const WORD_GAP: f64 = 0.5;
/// How far left of the column words start, at the left of the notehead.
const START: f64 = 0.6;

pub(crate) fn draw(system: &System<'_>, beat: &PlacedBeat<'_>, ink: &mut Ink) {
    let marks = &beat.data.marks;
    if marks.fermata {
        ink.marks.push(fermata(system, beat));
    }
    let words = [
        (&marks.text, MarkClass::Text, TextRole::Italic, TEXT_SIZE),
        (
            &marks.chord_name,
            MarkClass::ChordName,
            TextRole::Chord,
            CHORD_SIZE,
        ),
    ];
    for (value, class, role, size) in words {
        if let Some(value) = value {
            let value = fitted(system, value.as_str(), role, size);
            ink.marks
                .push(line_of_words(system, beat, class, value, (role, size)));
        }
    }
}

/// `value`, cut short with an ellipsis when the system has no room for all of it.
fn fitted(system: &System<'_>, value: &str, role: TextRole, size: f64) -> String {
    let room = system.right - system.left - 2.0 * INSET - WORD_GAP;
    if text_width(role, value, size) <= room {
        return value.to_string();
    }
    let mut kept: String = value.to_string();
    while !kept.is_empty() && text_width(role, &format!("{kept}\u{2026}"), size) > room {
        kept.pop();
    }
    format!("{kept}\u{2026}")
}

fn line_of_words(
    system: &System<'_>,
    beat: &PlacedBeat<'_>,
    class: MarkClass,
    value: String,
    (role, size): (TextRole, f64),
) -> Mark {
    let width = text_width(role, &value, size) + WORD_GAP;
    let left = system.fit(beat.x - START, width);
    let address = Some(beat.address());
    Mark {
        class,
        left,
        right: left + width,
        height: size,
        bar: beat.bar,
        beat: beat.beat,
        draw: Box::new(move |bottom| {
            vec![DrawItem::Text {
                at: Point {
                    x: left,
                    y: bottom - DESCENT * size,
                },
                role,
                value,
                size,
                address,
            }]
        }),
    }
}

fn fermata(system: &System<'_>, beat: &PlacedBeat<'_>) -> Mark {
    let sign = glyph_bounds(Point { x: 0.0, y: 0.0 }, FERMATA, bravura::EM)
        .expect("the fermata has a box");
    let left = system.fit(beat.x - sign.width / 2.0, sign.width);
    let address = Some(beat.address());
    Mark {
        class: MarkClass::Fermata,
        left,
        right: left + sign.width,
        height: sign.height,
        bar: beat.bar,
        beat: beat.beat,
        draw: Box::new(move |bottom| {
            vec![DrawItem::Glyph {
                origin: Point {
                    x: left - sign.at.x,
                    y: bottom - sign.at.y - sign.height,
                },
                codepoint: FERMATA,
                em: bravura::EM,
                address,
            }]
        }),
    }
}
