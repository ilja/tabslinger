//! The barline that closes each bar, plain or with repeat signs.

use std::ops::Range;

use tabslinger_core::Address;

use crate::prefix;
use crate::repeats::{self, BarSpan};
use crate::staves;
use crate::system::{Layers, Placement, SystemInput};

/// Whether the repeat start of bar `bar_index` shares the barline before it.
pub(super) fn joins_barline(
    input: &SystemInput<'_>,
    range: &Range<usize>,
    bar_index: usize,
) -> bool {
    if bar_index == range.start || !input.masters[bar_index].repeat_start {
        return false;
    }
    let before = prefix::key_before(input.masters, bar_index);
    let key = input.masters[bar_index].key;
    input.spacings[bar_index].prefix == 0.0 && prefix::key_room(before, key).inline == 0.0
}

/// The barline that closes a bar, with the repeat signs that meet there.
pub(super) fn emit_closing(
    input: &SystemInput<'_>,
    range: &Range<usize>,
    bar_index: usize,
    place: &mut Placement<'_>,
    layers: &mut Layers,
    (span_left, last_beat): (f64, Option<Address>),
) {
    let last = bar_index + 1 == range.end;
    let end_x = if last { place.right } else { place.cursor };
    let plays = input.masters[bar_index].repeat_end;
    let starts = !last && joins_barline(input, range, bar_index + 1);
    if plays.is_some() || starts {
        // The thick line reaches no further right than a thin barline would.
        let x = end_x - repeats::THICK_SHIFT;
        layers.add_repeat(repeats::barline(x, plays.is_some(), starts, last_beat));
    } else {
        layers
            .barlines
            .extend(staves::closing_barline(end_x, last_beat));
    }
    if let Some(plays) = plays.map(|plays| plays.get()).filter(|&plays| plays > 2) {
        layers
            .marks
            .push(repeats::play_count(bar_index, end_x, plays));
    }
    place.spans.push(BarSpan {
        bar: bar_index,
        left: span_left,
        right: end_x,
    });
}
