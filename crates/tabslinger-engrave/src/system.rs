//! Painting one system: both staves, the left prefix and every bar.

use std::ops::Range;

use tabslinger_core::{Address, Bar, Beat, MasterBar};

use crate::bar_header::bar_header;
use crate::beam_draw;
use crate::beams::whole_address;
use crate::beat_spacing::BarSpacing;
use crate::draw_item::DrawItem;
use crate::fret_text::emit_notes;
use crate::marks::SectionMark;
use crate::metrics::T;
use crate::notation::PreparedBar;
use crate::overlays;
use crate::prefix;
use crate::score_layout::BeatColumn;
use crate::staves;
use crate::ties;

#[cfg(test)]
mod tests;

/// The shared inputs of one system: the song's bars and one track's, with their spacing,
/// prepared notation and section marks.
pub(crate) struct SystemInput<'a> {
    pub(crate) masters: &'a [MasterBar],
    pub(crate) bars: &'a [Bar],
    pub(crate) spacings: &'a [BarSpacing],
    pub(crate) prepared: &'a [PreparedBar],
    pub(crate) sections: &'a [Option<SectionMark>],
}

/// The items of a system by paint layer, bottom first.
#[derive(Default)]
struct Layers {
    barlines: Vec<DrawItem>,
    ledgers: Vec<DrawItem>,
    primary_beams: Vec<DrawItem>,
    secondary_beams: Vec<DrawItem>,
    stems: Vec<DrawItem>,
    masks: Vec<DrawItem>,
    keys: Vec<DrawItem>,
    meter: Vec<DrawItem>,
    beat_glyphs: Vec<DrawItem>,
    numbers: Vec<DrawItem>,
    frets: Vec<DrawItem>,
    ghosts: Vec<DrawItem>,
    pills: Vec<DrawItem>,
    tempos: Vec<DrawItem>,
}

/// Where the next bar of a system starts.
struct Placement {
    left: f64,
    right: f64,
    factor: f64,
    cursor: f64,
}

/// The drawing list of one system, in paint order.
pub(crate) fn emit_system(
    input: &SystemInput<'_>,
    range: Range<usize>,
    left: f64,
    width: f64,
    factor: f64,
) -> (Vec<DrawItem>, Vec<BeatColumn>) {
    let right = left + width;
    let first_master = &input.masters[range.start];
    let key_before = prefix::key_before(input.masters, range.start);
    let opening_signs = prefix::key_signs(key_before, first_master.key);
    let reserve = prefix::key_room(key_before, first_master.key).opening;
    let mut place = Placement {
        left,
        right,
        factor,
        cursor: left + reserve,
    };
    let mut layers = Layers::default();
    let mut columns = Vec::new();
    for bar_index in range.clone() {
        emit_bar(
            input,
            &range,
            bar_index,
            &mut place,
            &mut layers,
            &mut columns,
        );
    }
    let tie_items = ties::tie_items(input.bars, input.prepared, range.clone(), &columns, right);

    let mut items = staves::staff_lines(left, right);
    items.extend(staves::string_lines(left, right));
    let opens_on = beats(&input.bars[range.start])
        .first()
        .map(|_| whole_address(range.start, 0));
    items.push(staves::opening_barline(left, opens_on));
    items.extend(layers.barlines);
    items.extend(layers.ledgers);
    items.extend(layers.primary_beams);
    items.extend(layers.secondary_beams);
    items.extend(layers.stems);
    items.extend(tie_items);
    items.extend(layers.masks);
    items.push(staves::guitar_clef(left));
    items.extend(prefix::opening_key(left, T, &opening_signs));
    items.extend(layers.keys);
    items.push(staves::tab_clef(left));
    items.extend(layers.meter);
    items.extend(layers.beat_glyphs);
    items.extend(layers.numbers);
    items.extend(layers.frets);
    items.extend(layers.ghosts);
    items.extend(layers.pills);
    items.extend(layers.tempos);
    (items, columns)
}

/// Add one bar to the layers and move the placement past it.
fn emit_bar(
    input: &SystemInput<'_>,
    range: &Range<usize>,
    bar_index: usize,
    place: &mut Placement,
    layers: &mut Layers,
    columns: &mut Vec<BeatColumn>,
) {
    let bar = &input.bars[bar_index];
    let master = &input.masters[bar_index];
    let opens = bar_index == range.start;
    let bar_beats = beats(bar);
    let first_beat = (!bar_beats.is_empty()).then(|| whole_address(bar_index, 0));
    let header_x = if opens { place.left } else { place.cursor };
    let header = bar_header(
        bar_index,
        header_x,
        bar,
        input.masters,
        input.sections[bar_index].as_ref(),
        first_beat,
    );
    layers.numbers.extend(header.numbers);
    layers.pills.extend(header.pill);
    layers.tempos.extend(header.tempo);

    let spacing = &input.spacings[bar_index];
    let inline = emit_bar_prefix(input, bar_index, opens, place, layers, first_beat);
    place.cursor += inline + spacing.fixed();
    let mut beat_x = vec![0.0; bar_beats.len()];
    for column in &spacing.columns {
        let x = place.cursor;
        columns.push(BeatColumn {
            bar: bar_index,
            beat: column.beat.unwrap_or(bar_beats.len()),
            x,
        });
        match column.beat {
            Some(beat_index) => {
                beat_x[beat_index] = x;
                emit_beat(input, bar_index, beat_index, x, layers);
            }
            None => layers
                .ghosts
                .extend(overlays::ghost_rest(bar_index, bar, master.meter, x)),
        }
        place.cursor += place.factor * column.step;
    }
    if let Some(prepared_bar) = input.prepared.get(bar_index) {
        let drawing = beam_draw::draw_bar(bar_index, prepared_bar, &beat_x);
        layers.primary_beams.extend(drawing.primary);
        layers.secondary_beams.extend(drawing.secondary);
        layers.stems.extend(drawing.stems);
    }
    let last_beat = bar_beats
        .len()
        .checked_sub(1)
        .map(|beat| whole_address(bar_index, beat));
    let end_x = if bar_index + 1 == range.end {
        place.right
    } else {
        place.cursor
    };
    layers
        .barlines
        .extend(staves::closing_barline(end_x, last_beat));
}

/// The key signature and meter before a bar's first column. Returns the width a key change
/// takes inside the system.
fn emit_bar_prefix(
    input: &SystemInput<'_>,
    bar_index: usize,
    opens: bool,
    place: &Placement,
    layers: &mut Layers,
    first_beat: Option<Address>,
) -> f64 {
    let master = &input.masters[bar_index];
    let before = prefix::key_before(input.masters, bar_index);
    let inline = if opens {
        0.0
    } else {
        prefix::key_room(before, master.key).inline
    };
    if inline > 0.0 {
        let signs = prefix::key_signs(before, master.key);
        layers
            .keys
            .extend(prefix::draw_signs(place.cursor + 0.5, T, &signs));
    }
    if input.spacings[bar_index].prefix > 0.0 {
        let box_x = if opens {
            place.cursor - 1.25
        } else {
            place.cursor + 0.5 + inline
        };
        layers
            .meter
            .extend(prefix::meter_digits(T, box_x, master.meter, first_beat));
    }
    inline
}

/// The fret numbers, ledger lines and glyphs of one beat in the column at `x`.
fn emit_beat(
    input: &SystemInput<'_>,
    bar_index: usize,
    beat_index: usize,
    x: f64,
    layers: &mut Layers,
) {
    let beat = &beats(&input.bars[bar_index])[beat_index];
    emit_notes(
        beat.content.notes(),
        whole_address(bar_index, beat_index),
        x,
        &mut layers.masks,
        &mut layers.frets,
    );
    if let Some(prepared) = input.prepared[bar_index].beats.get(beat_index) {
        prepared.push_ledgers(bar_index, beat_index, x, &mut layers.ledgers);
        prepared.push_glyphs(bar_index, beat_index, x, &mut layers.beat_glyphs);
    }
}

fn beats(bar: &Bar) -> &[Beat] {
    bar.voices
        .first()
        .map_or(&[][..], |voice| voice.beats.as_slice())
}
