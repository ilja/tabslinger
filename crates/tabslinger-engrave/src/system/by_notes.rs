//! What stands by the notes of a beat: signs, grace notes and tremolo strokes. Each reports
//! the room it takes, for the stacked marks to keep clear of.

use tabslinger_core::Beat;

use crate::beams::beat_address;
use crate::draw_item::{DrawItem, Point};
use crate::grace::{self, MainNote};
use crate::ink;
use crate::notation::{PreparedBar, PreparedBeat, PreparedVoice};
use crate::note_signs;
use crate::rake;
use crate::stacking::{MarkBox, MarkClass};
use crate::system::Layers;

/// How far a sign steps to get clear, and how often.
const CLEAR_STEP: f64 = 0.25;
const CLEAR_STEPS: u32 = 48;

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
    let address = beat_address(prepared.voice, bar, index);
    let ink = grace::draw(&prepared.grace, beat, x, &main, address);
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

pub(super) fn emit_rake(
    prepared: &PreparedBeat,
    x: f64,
    (bar, index): (usize, usize),
    layers: &mut Layers,
) {
    if prepared.rake.is_empty() {
        return;
    }
    let address = beat_address(prepared.voice, bar, index);
    // Where voices share the staff, another voice's beams run where the x heads would
    // stand; the tab alone shows the rake there.
    let staff = prepared.side.is_none();
    let ink = rake::draw(&prepared.rake, x, staff, address);
    layers
        .fixed
        .extend(fixed_mark(MarkClass::Grace, bar, index, ink.staff.iter()));
    let tab = ink.masks.iter().chain(&ink.frets);
    layers
        .fixed
        .extend(fixed_mark(MarkClass::GraceTab, bar, index, tab));
    layers.beat_glyphs.extend(ink.staff);
    layers.masks.extend(ink.masks);
    layers.frets.extend(ink.frets);
}

/// The tremolo strokes of one bar, on the stems that its beams settled.
pub(super) fn emit_tremolos(
    bar: usize,
    prepared: &PreparedVoice,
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
        let address = beat_address(prepared.voice, bar, index);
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

/// The accents and staccato of a voice that shares its bar, past the ends of its stems.
pub(super) fn emit_stem_signs(
    bar: usize,
    (all, prepared): (&PreparedBar, &PreparedVoice),
    beats: &[Beat],
    beat_x: &[f64],
    stems: &[DrawItem],
    layers: &mut Layers,
) {
    for (index, (beat, data)) in prepared.beats.iter().zip(beats).enumerate() {
        let tip = stems.iter().find_map(|item| match item {
            DrawItem::Line { to, address, .. } if address.is_some_and(|at| at.beat == index) => {
                Some(to.y)
            }
            _ => None,
        });
        let address = beat_address(prepared.voice, bar, index);
        let column = column_reach(all, prepared.columns[index]);
        let mut items: Vec<DrawItem> = note_signs::at_stem(beat, data, tip, &column)
            .iter()
            .map(|sign| sign.item(beat_x[index], address))
            .collect();
        if let Some(side) = beat.side {
            move_clear(&mut items, side.q(), &layers.fixed);
        }
        layers.fixed.extend(fixed_mark(
            MarkClass::Articulation,
            bar,
            index,
            items.iter(),
        ));
        layers.staff_signs.extend(items);
    }
}

/// Move `items` outward while they meet a mark that stands by another voice's notes.
fn move_clear(items: &mut [DrawItem], side: f64, marks: &[MarkBox]) {
    for _ in 0..CLEAR_STEPS {
        let Some(own) = ink::union(&ink::ink_of(items.iter())) else {
            return;
        };
        let meets = marks.iter().any(|mark| {
            let other = mark.bounds;
            own.at.x < other.at.x + other.width
                && other.at.x < own.at.x + own.width
                && own.at.y < other.at.y + other.height
                && other.at.y < own.at.y + own.height
        });
        if !meets {
            return;
        }
        items
            .iter_mut()
            .for_each(|item| item.shift(0.0, side * CLEAR_STEP));
    }
}

/// The heights of the heads and rests of every voice in the column, with what reaches above
/// and below them.
fn column_reach(bar: &PreparedBar, column: usize) -> Vec<f64> {
    let mut reach = Vec::new();
    for voice in &bar.voices {
        let beats = voice.beats.iter().zip(&voice.columns);
        for (beat, _) in beats.filter(|&(_, &at)| at == column) {
            // Ghost parentheses stand a little taller than their head.
            reach.extend(
                beat.heads
                    .iter()
                    .flat_map(|head| [head.y - 0.25, head.y + 0.25]),
            );
            if let Some(rest) = &beat.rest {
                reach.extend([rest.y - 1.0, rest.y + 1.0]);
            }
        }
    }
    reach
}

/// The signs by a beat's noteheads.
pub(super) fn emit_signs(
    prepared: &PreparedBeat,
    x: f64,
    (bar, beat): (usize, usize),
    layers: &mut Layers,
) {
    let address = beat_address(prepared.voice, bar, beat);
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
