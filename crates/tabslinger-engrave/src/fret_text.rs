//! The fret numbers of one beat and the paper masks behind them.

use tabslinger_core::{Address, Note, STRING_COUNT};

use crate::beat_spacing::{fret_token, mask_width};
use crate::draw_item::{DrawItem, Point, TextRole};
use crate::metrics::{BASELINE_DELTA, FRET_SIZE, MASK_HEIGHT, string_y};

/// Paper masks and fret text for one beat, centred on `x` and moved by each string's `dx`.
pub(crate) fn emit_notes(
    notes: impl Iterator<Item = Note>,
    beat: Address,
    (x, dx): (f64, [f64; STRING_COUNT as usize]),
    masks: &mut Vec<DrawItem>,
    frets: &mut Vec<DrawItem>,
) {
    let mut notes: Vec<Note> = notes.collect();
    notes.sort_by_key(|note| note.string);
    for note in notes {
        let y = string_y(note.string);
        let x = x + dx[usize::from(note.string - 1)];
        let address = Some(Address {
            string: Some(note.string),
            ..beat
        });
        let mask_w = mask_width(note.fret);
        masks.push(DrawItem::Rect {
            at: Point {
                x: x - mask_w / 2.0,
                y: y - MASK_HEIGHT / 2.0,
            },
            width: mask_w,
            height: MASK_HEIGHT,
            address,
        });
        frets.push(DrawItem::Text {
            at: Point {
                x,
                y: y + BASELINE_DELTA,
            },
            role: TextRole::Fret,
            value: fret_token(note.fret),
            size: FRET_SIZE,
            address,
        });
    }
}
