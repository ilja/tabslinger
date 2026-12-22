//! Drawing what the techniques of one system add to its staves.

mod bends;
mod gestures;
mod labels;
mod links;
mod over_staff;
mod ranges;
mod slides;
mod slurs;
mod spacing;
mod staff_signs;
mod tab_signs;
mod whammy;

use std::ops::Range;

use tabslinger_core::{Address, Bar, Beat, Note};

pub(crate) use gestures::ARPEGGIO_ROOM;
pub(crate) use links::{Link, note_links};
pub(crate) use spacing::extra_room;
pub(crate) use staff_signs::marks as staff_sign_marks;
pub(crate) use tab_signs::sign_room;

use crate::beams::beat_address;
use crate::beat_spacing::mask_width;
use crate::draw_item::{DrawItem, Point, Segment, TextRole};
use crate::notation::{HeadLayout, PreparedBeat};
use crate::stacking::Mark;
use crate::text_width::text_width;

/// Room a mark keeps from the ends of its system.
const INSET: f64 = 0.25;

/// One beat of a system, where it is drawn.
#[derive(Clone)]
pub(crate) struct PlacedBeat<'a> {
    pub(crate) bar: usize,
    pub(crate) voice: usize,
    pub(crate) beat: usize,
    pub(crate) data: &'a Beat,
    /// The column.
    pub(crate) x: f64,
    /// Where its time ends: the next column or the closing barline.
    pub(crate) end: f64,
    pub(crate) prepared: Option<&'a PreparedBeat>,
}

impl PlacedBeat<'_> {
    /// The notes from the highest string down.
    pub(crate) fn notes(&self) -> Vec<Note> {
        let mut notes: Vec<Note> = self.data.content.notes().collect();
        notes.sort_by_key(|note| note.string);
        notes
    }

    pub(crate) fn address(&self) -> Address {
        beat_address(self.voice, self.bar, self.beat)
    }

    pub(crate) fn note_address(&self, string: u8) -> Option<Address> {
        Some(Address {
            string: Some(string),
            ..self.address()
        })
    }

    pub(crate) fn head(&self, string: u8) -> Option<&HeadLayout> {
        self.prepared?
            .heads
            .iter()
            .find(|head| head.string == string)
    }

    /// The x of the number of `string`, which stands aside for another voice.
    pub(crate) fn number_x(&self, string: u8) -> f64 {
        self.prepared
            .map_or(self.x, |prepared| prepared.tab_x(self.x, string))
    }

    /// The offset of the leftmost and rightmost number from the column.
    fn spread(&self) -> (f64, f64) {
        self.data
            .content
            .notes()
            .map(|note| self.number_x(note.string) - self.x)
            .fold((0.0, 0.0), |(low, high), dx| (dx.min(low), dx.max(high)))
    }

    /// Half the width of the widest fret number.
    pub(crate) fn half_mask(&self) -> f64 {
        self.data
            .content
            .notes()
            .map(|note| mask_width(note.fret) / 2.0)
            .fold(mask_width(tabslinger_core::Fret::Number(0)) / 2.0, f64::max)
    }

    /// The x left of which nothing of the beat's numbers and signs stands.
    pub(crate) fn left_edge(&self) -> f64 {
        let grace = self.prepared.map_or(0.0, |prepared| prepared.lead_left);
        self.x - (self.reach(|(before, _)| before) - self.spread().0).max(grace)
    }

    /// The x right of which nothing of the beat's numbers and signs stands.
    pub(crate) fn right_edge(&self) -> f64 {
        self.x + self.spread().1 + self.reach(|(_, after)| after)
    }

    fn reach(&self, side: impl Fn((f64, f64)) -> f64) -> f64 {
        let widest = self
            .data
            .content
            .notes()
            .map(|note| side(tab_signs::sign_room(note)))
            .fold(0.0, f64::max);
        self.half_mask() + widest
    }
}

/// The beats of one voice of a system and the edges their marks stay within.
pub(crate) struct System<'a> {
    pub(crate) voice: usize,
    pub(crate) bars: &'a [Bar],
    pub(crate) range: Range<usize>,
    pub(crate) beats: Vec<PlacedBeat<'a>>,
    /// The beats of every voice.
    pub(crate) all: &'a [PlacedBeat<'a>],
    pub(crate) left: f64,
    pub(crate) right: f64,
    /// The stems of the system, which slurs pass clear of.
    pub(crate) stems: &'a [DrawItem],
}

impl<'a> System<'a> {
    /// The beats of this voice in bar `bar`.
    pub(crate) fn beats_of(&self, bar: usize) -> &'a [Beat] {
        self.bars
            .get(bar)
            .and_then(|bar| bar.voices.get(self.voice))
            .map_or(&[], |voice| &voice.beats)
    }

    pub(crate) fn beat(&self, bar: usize, beat: usize) -> Option<&PlacedBeat<'a>> {
        self.beats
            .iter()
            .find(|placed| placed.bar == bar && placed.beat == beat)
    }

    /// Where the numbers and signs of the column at `x` end, when voices share it.
    pub(crate) fn shared_column_end(&self, x: f64) -> Option<f64> {
        let column = self.all.iter().filter(|placed| (placed.x - x).abs() < 1e-9);
        let shared = column.clone().count() > 1;
        let end = column.map(PlacedBeat::right_edge).max_by(f64::total_cmp);
        end.filter(|_| shared)
    }

    /// Where the numbers and signs of the column after `x` start, in any voice.
    pub(crate) fn next_column(&self, x: f64) -> Option<f64> {
        let after = self.all.iter().filter(|placed| placed.x > x + 1e-9);
        let nearest = after
            .clone()
            .map(|placed| placed.x)
            .min_by(f64::total_cmp)?;
        after
            .filter(|placed| placed.x < nearest + 1e-9)
            .map(PlacedBeat::left_edge)
            .min_by(f64::total_cmp)
    }

    /// The left edge of a box `width` wide, as close to `left` as the system allows.
    pub(crate) fn fit(&self, left: f64, width: f64) -> f64 {
        left.min(self.right - INSET - width).max(self.left + INSET)
    }
}

/// What the techniques add to a system, in the plain positions of the staves.
#[derive(Default)]
pub(crate) struct Ink {
    /// Slurs and slide lines on the notation staff.
    pub(crate) staff: Vec<DrawItem>,
    /// Paper behind the tab's signs, under the fret numbers.
    pub(crate) masks: Vec<DrawItem>,
    /// Arcs, slide lines, brackets and arrows on the tab.
    pub(crate) tab: Vec<DrawItem>,
    /// What stacks outside the staves.
    pub(crate) marks: Vec<Mark>,
}

pub(crate) fn draw(system: &System<'_>, links: &[Link]) -> Ink {
    let mut ink = Ink::default();
    slurs::draw(system, links, &mut ink);
    slides::draw(system, links, &mut ink);
    for beat in &system.beats {
        tab_signs::draw(beat, &mut ink);
        labels::draw(system, beat, &mut ink);
        over_staff::draw(system, beat, &mut ink);
        bends::draw(system, beat, &mut ink);
        gestures::draw(system, beat, &mut ink);
    }
    whammy::draw(system, &mut ink);
    ranges::draw(system, &mut ink);
    ink
}

/// A straight stroke.
pub(crate) fn line(
    from: Point,
    to: Point,
    thickness: f64,
    dash: Option<(f64, f64)>,
    address: Option<Address>,
) -> DrawItem {
    DrawItem::Stroke {
        start: from,
        segments: vec![Segment::Line(to)],
        thickness,
        dash,
        address,
    }
}

/// A label centred on `x` with its baseline at `y`.
pub(crate) fn text(
    x: f64,
    y: f64,
    role: TextRole,
    value: &str,
    size: f64,
    address: Option<Address>,
) -> DrawItem {
    let at_x = match role {
        TextRole::Italic | TextRole::BoldItalic => x - text_width(role, value, size) / 2.0,
        _ => x,
    };
    DrawItem::Text {
        at: Point { x: at_x, y },
        role,
        value: value.to_string(),
        size,
        address,
    }
}

#[cfg(test)]
mod tests;
