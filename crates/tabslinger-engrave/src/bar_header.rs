//! The bar number line of one bar: section mark, number, length pill and tempo mark.

use tabslinger_core::{Address, Bar, MasterBar};

use crate::draw_item::{Bounds, DrawItem, Point, TextRole};
use crate::ink::ink_of;
use crate::marks::{self, SectionMark};
use crate::metrics::{BAR_NUMBER_Y, BAR_OFFSET, NUMBER_SIZE};
use crate::overlays;
use crate::score_layout::PILL_HEIGHT;

/// Room for a bar number that no pill follows.
const NUMBER_ROOM: f64 = 3.0;
/// Room between a pill and the mark after it.
const MARK_GAP: f64 = 1.25;
/// Least room between the lines of two bars.
const HEADER_GAP: f64 = 0.75;
/// Top of the line; the pill and the section box have the same top.
const BOX_TOP: f64 = -0.125;

/// The bar number line of one bar, split by paint layer.
pub(crate) struct BarHeader {
    /// The section mark and the bar number.
    pub(crate) numbers: Vec<DrawItem>,
    pub(crate) pills: Vec<DrawItem>,
    pub(crate) tempo: Vec<DrawItem>,
}

impl BarHeader {
    /// The room the line takes, one box over all of its items.
    pub(crate) fn bounds(&self) -> Option<Bounds> {
        let boxes = ink_of(self.numbers.iter().chain(&self.pills).chain(&self.tempo));
        let left = boxes.iter().map(|bounds| bounds.at.x).reduce(f64::min)?;
        let right = boxes
            .iter()
            .map(|bounds| bounds.at.x + bounds.width)
            .reduce(f64::max)?;
        Some(Bounds {
            at: Point {
                x: left,
                y: BOX_TOP,
            },
            width: right - left,
            height: PILL_HEIGHT,
        })
    }
}

/// The narrowest a bar can be so that its line stays clear of the next one.
pub(crate) fn header_room(
    bar_index: usize,
    bar: &Bar,
    masters: &[MasterBar],
    section: Option<&SectionMark>,
) -> f64 {
    bar_header(bar_index, 0.0, bar, masters, section, None)
        .bounds()
        .map_or(0.0, |bounds| bounds.at.x + bounds.width + HEADER_GAP)
}

/// Lay out the line of bar `bar_index`, starting at the bar's left edge `x`. `first_beat` is
/// the address the bar number stands for.
pub(crate) fn bar_header(
    bar_index: usize,
    x: f64,
    bar: &Bar,
    masters: &[MasterBar],
    section: Option<&SectionMark>,
    first_beat: Option<Address>,
) -> BarHeader {
    let mut numbers = Vec::new();
    let mut number_x = x + BAR_OFFSET;
    if let Some(section) = section {
        numbers.extend(section.draw(bar_index, number_x));
        number_x += section.width();
    }
    numbers.push(DrawItem::Text {
        at: Point {
            x: number_x,
            y: BAR_NUMBER_Y,
        },
        role: TextRole::BarNumber,
        value: (bar_index + 1).to_string(),
        size: NUMBER_SIZE,
        address: first_beat,
    });
    let pills = overlays::pills(bar_index, number_x, bar, masters[bar_index].meter);
    let after_number = match pills.last() {
        Some(DrawItem::BarPill { at, width, .. }) => at.x + width + MARK_GAP,
        _ => number_x + NUMBER_ROOM,
    };
    let tempo = marks::tempo_change(masters, bar_index)
        .map(|bpm| marks::tempo_mark(after_number, bpm).to_vec())
        .unwrap_or_default();
    BarHeader {
        numbers,
        pills,
        tempo,
    }
}
