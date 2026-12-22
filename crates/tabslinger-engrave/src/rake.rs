//! The rake before a beat: small x's on the strings the pick crosses, in playing order, on the
//! tab and, where there is room, as x heads on the staff.

use tabslinger_core::{Address, Beat};

use crate::beat_spacing::mask_width;
use crate::bravura;
use crate::draw_item::{DrawItem, Point, TextRole};
use crate::metrics::{FRET_SIZE, MASK_HEIGHT, T, string_y};
use crate::notation::PreparedBeat;
use crate::techniques::extra_room;

#[cfg(test)]
mod tests;

/// The size of the small x heads beside full ones.
const SCALE: f64 = 0.66;
const TAB_SCALE: f64 = 0.72;
/// Room between the last x and the beat's signs.
const BEFORE_MAIN: f64 = 0.5;
/// Room between two x's.
const BETWEEN: f64 = 0.1;
/// The staff step of a muted note.
const MUTED_STEP: u8 = 8;

/// One raked string, `dx` from its beat's column to the centre of its x.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RakeHead {
    string: u8,
    pub(crate) dx: f64,
}

/// Half the width of an x head, which the smaller tab letter fits in.
pub(crate) fn half_width() -> f64 {
    bravura::NOTEHEAD_X_BLACK.glyph.ink_width * SCALE / 2.0
}

/// Place the x's of `beat`, whose own ink reaches `main_before` left of its column. Returns
/// them in playing order with the room the whole beat then needs on its left.
pub(crate) fn place(beat: &Beat, main_before: f64) -> (Vec<RakeHead>, f64) {
    let strings = beat.raked_strings();
    if strings.is_empty() {
        return (Vec::new(), 0.0);
    }
    let half = half_width();
    let mut right = -(main_before + BEFORE_MAIN);
    let mut heads: Vec<RakeHead> = strings
        .into_iter()
        .rev()
        .map(|string| {
            let dx = right - half;
            right = dx - half - BETWEEN;
            RakeHead { string, dx }
        })
        .collect();
    heads.reverse();
    (heads, -right)
}

/// Give `prepared` the x's of the rake of `beat`. A raked beat has no grace notes.
pub(crate) fn add_rake(prepared: &mut PreparedBeat, beat: &Beat) {
    let signs = prepared
        .left
        .max(widest_mask(beat) / 2.0 + extra_room(beat).0);
    let (heads, room) = place(beat, signs);
    if !heads.is_empty() {
        (prepared.rake, prepared.lead_left) = (heads, room);
    }
}

fn widest_mask(beat: &Beat) -> f64 {
    let notes = beat.content.notes();
    notes.map(|note| mask_width(note.fret)).fold(0.0, f64::max)
}

/// The small x heads on the staff of the beat whose column is at `x`.
pub(crate) fn staff_heads(
    heads: &[RakeHead],
    x: f64,
    address: Address,
) -> impl Iterator<Item = DrawItem> {
    let glyph = bravura::NOTEHEAD_X_BLACK.glyph;
    heads.iter().map(move |head| DrawItem::Glyph {
        origin: Point {
            x: x + head.dx - glyph.ink_width * SCALE / 2.0,
            y: T + f64::from(MUTED_STEP) / 2.0,
        },
        codepoint: glyph.codepoint,
        em: bravura::EM * SCALE,
        address: Some(address),
    })
}

/// What the rake of one beat paints on the tab, in the plain positions of the staves.
#[derive(Default)]
pub(crate) struct RakeInk {
    pub(crate) masks: Vec<DrawItem>,
    pub(crate) frets: Vec<DrawItem>,
}

/// Draw the x's of the beat whose column is at `x` on the tab.
pub(crate) fn draw(heads: &[RakeHead], x: f64, address: Address) -> RakeInk {
    let mut ink = RakeInk::default();
    let address = Some(address);
    for head in heads {
        let centre = x + head.dx;
        let y = string_y(head.string);
        let width = 2.0 * half_width();
        let height = MASK_HEIGHT * TAB_SCALE;
        ink.masks.push(DrawItem::Rect {
            at: Point {
                x: centre - width / 2.0,
                y: y - height / 2.0,
            },
            width,
            height,
            address,
        });
        ink.frets.push(DrawItem::Text {
            at: Point {
                x: centre,
                y: y + 0.42,
            },
            role: TextRole::Fret,
            value: "x".to_string(),
            size: FRET_SIZE * TAB_SCALE,
            address,
        });
    }
    ink
}
