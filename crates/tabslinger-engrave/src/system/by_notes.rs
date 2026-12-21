//! What stands by the notes of a beat: signs, grace notes and tremolo strokes. Each reports
//! the room it takes, for the stacked marks to keep clear of.

use tabslinger_core::Beat;

use crate::beams::whole_address;
use crate::draw_item::{DrawItem, Point};
use crate::grace::{self, MainNote};
use crate::ink;
use crate::notation::{PreparedBar, PreparedBeat};
use crate::note_signs;
use crate::stacking::{MarkBox, MarkClass};
use crate::system::Layers;

pub(super) fn emit_grace(
    beat: &Beat,
    prepared: &PreparedBeat,
    x: f64,
    (bar, index): (usize, usize),
    layers: &mut Layers,
) {
    if prepared.grace.is_empty() {
        return;
    }
    let main: Vec<MainNote> = beat
        .content
        .notes()
        .filter_map(|note| {
            let head = prepared
                .heads
                .iter()
                .find(|head| head.string == note.string)?;
            let left = head
                .accidental
                .map_or(head.pen_x, |sign| sign.pen_x.min(head.pen_x));
            Some(MainNote {
                string: note.string,
                head: Point {
                    x: x + head.pen_x + head.glyph.glyph.ink_width / 2.0,
                    y: head.y,
                },
                head_left: x + left,
                slur_y: note_signs::reach(prepared, 1.0)
                    .map_or(head.y + 0.75, |edge| (edge + 0.2).max(head.y + 0.75)),
                fret: note.fret,
            })
        })
        .collect();
    let ink = grace::draw(&prepared.grace, beat, x, &main, whole_address(bar, index));
    layers
        .fixed
        .extend(fixed_mark(MarkClass::Grace, bar, index, ink.staff_items()));
    layers
        .fixed
        .extend(fixed_mark(MarkClass::GraceTab, bar, index, ink.tab_items()));
    layers.ledgers.extend(ink.ledgers);
    layers.beat_glyphs.extend(ink.glyphs);
    layers.stems.extend(ink.stems);
    layers.primary_beams.extend(ink.beams);
    layers.staff_signs.extend(ink.slash);
    layers.staff_signs.extend(ink.staff);
    layers.masks.extend(ink.masks);
    layers.frets.extend(ink.frets);
    layers.tab_signs.extend(ink.tab);
}

/// The tremolo strokes of one bar, on the stems that its beams settled.
pub(super) fn emit_tremolos(
    bar: usize,
    prepared: &PreparedBar,
    beat_x: &[f64],
    stems: &[DrawItem],
    layers: &mut Layers,
) {
    for (index, beat) in prepared.beats.iter().enumerate() {
        let stem = stems.iter().find_map(|item| match item {
            DrawItem::Line { to, address, .. } if address.is_some_and(|at| at.beat == index) => {
                Some((to.x, to.y))
            }
            _ => None,
        });
        let address = whole_address(bar, index);
        let strokes = note_signs::tremolo(beat, beat.strokes, stem, beat_x[index], address);
        if let Some(strokes) = strokes {
            layers.fixed.extend(fixed_mark(
                MarkClass::Tremolo,
                bar,
                index,
                std::iter::once(&strokes),
            ));
            layers.staff_signs.push(strokes);
        }
    }
}

/// The box of a mark that stands by its notes, from what it paints.
fn fixed_mark<'a>(
    class: MarkClass,
    bar: usize,
    beat: usize,
    items: impl Iterator<Item = &'a DrawItem>,
) -> Option<MarkBox> {
    Some(MarkBox {
        class,
        bar,
        beat,
        bounds: ink::union(&ink::ink_of(items))?,
    })
}

/// The signs by a beat's noteheads.
pub(super) fn emit_signs(
    prepared: &PreparedBeat,
    x: f64,
    (bar, beat): (usize, usize),
    layers: &mut Layers,
) {
    let address = whole_address(bar, beat);
    for class in [
        MarkClass::Articulation,
        MarkClass::Parentheses,
        MarkClass::LeftFinger,
    ] {
        // Those left and right of the head have a box each.
        for left in [true, false] {
            let items: Vec<DrawItem> = prepared
                .signs
                .iter()
                .filter(|sign| sign.class == class && sign.is_left() == left)
                .map(|sign| sign.item(x, address))
                .collect();
            layers
                .fixed
                .extend(fixed_mark(class, bar, beat, items.iter()));
            layers.staff_signs.extend(items);
        }
    }
}
