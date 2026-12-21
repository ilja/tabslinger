//! What a beat carries above the staff: its fermata.

use crate::bravura;
use crate::draw_item::{DrawItem, Point};
use crate::ink::glyph_bounds;
use crate::stacking::{Mark, MarkClass};
use crate::techniques::{Ink, PlacedBeat, System};

const FERMATA: char = '\u{E4C0}';

pub(crate) fn draw(system: &System<'_>, beat: &PlacedBeat<'_>, ink: &mut Ink) {
    if beat.data.marks.fermata {
        ink.marks.push(fermata(system, beat));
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
