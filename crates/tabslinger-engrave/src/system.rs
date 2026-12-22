//! Painting one system: both staves, the left prefix and every bar.

use std::ops::Range;

use tabslinger_core::{Address, Bar, Beat, MAX_VOICES, MasterBar, Voice};

use crate::bar_header::bar_header;
use crate::beam_draw;
use crate::beams::beat_address;
use crate::beat_spacing::BarSpacing;
use crate::course;
use crate::draw_item::{Bounds, DrawItem};
use crate::frame::SystemFrame;
use crate::fret_text::emit_notes;
use crate::ink;
use crate::marks::SectionMark;
use crate::metrics::T;
use crate::notation::{PreparedBar, bar_rest, ghost_rest};
use crate::overlays::shown_voices;
use crate::prefix;
use crate::repeats::{self, BarSpan};
use crate::score_layout::BeatColumn;
use crate::stacking::{self, Mark, MarkBox, Obstacles};
use crate::staves;
use crate::techniques::{self, Link, PlacedBeat, System};
use crate::ties::{self, Ties};
use crate::tuplet_marks;

mod barlines;
mod by_notes;
#[cfg(test)]
mod tests;

use barlines::{emit_closing, joins_barline};
use by_notes::{emit_grace, emit_rake, emit_signs, emit_stem_signs, emit_tremolos};

/// The shared inputs of one system: the song's bars and one track's, with their spacing,
/// prepared notation and section marks.
pub(crate) struct SystemInput<'a> {
    pub(crate) track: usize,
    /// Every voice has its columns, for the cursor.
    pub(crate) voices_enabled: bool,
    pub(crate) masters: &'a [MasterBar],
    pub(crate) bars: &'a [Bar],
    pub(crate) spacings: &'a [BarSpacing],
    pub(crate) prepared: &'a [PreparedBar],
    pub(crate) sections: &'a [Option<SectionMark>],
    pub(crate) links: &'a [Link],
}

/// The drawing list of one system and the room it takes.
pub(crate) struct SystemInk {
    /// In paint order.
    pub(crate) items: Vec<DrawItem>,
    pub(crate) columns: Vec<BeatColumn>,
    pub(crate) frame: SystemFrame,
    pub(crate) marks: Vec<MarkBox>,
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
    clefs: Vec<DrawItem>,
    ties: Vec<DrawItem>,
    staff_signs: Vec<DrawItem>,
    tab_signs: Vec<DrawItem>,
    /// The room of each bar's number line, by bar.
    headers: Vec<(usize, Bounds)>,
    /// What stacks outside the staves.
    marks: Vec<Mark>,
    /// The room of what stands by its notes.
    fixed: Vec<MarkBox>,
}

/// Where the next bar of a system starts.
struct Placement<'a> {
    left: f64,
    right: f64,
    factor: f64,
    cursor: f64,
    beats: Vec<PlacedBeat<'a>>,
    spans: Vec<BarSpan>,
}

/// Lay out the system of the bars in `range`, `width` wide from `left`.
pub(crate) fn emit_system<'a>(
    input: &SystemInput<'a>,
    range: Range<usize>,
    left: f64,
    width: f64,
    factor: f64,
) -> SystemInk {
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
        beats: Vec::new(),
        spans: Vec::new(),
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
    layers.ties = ties::tie_items(&Ties {
        bars: input.bars,
        prepared: input.prepared,
        range: range.clone(),
        columns: &columns,
        right,
    });
    layers.clefs = vec![staves::guitar_clef(left)];
    layers
        .clefs
        .extend(prefix::opening_key(left, T, &opening_signs));
    let mut tab_clef = vec![staves::tab_clef(left)];
    let opens_on = first_beat(input, range.start);
    let mut opening = staves::opening_barline(left, opens_on);

    let mut marks = Vec::new();
    for voice in 0..MAX_VOICES as usize {
        let beats: Vec<PlacedBeat<'_>> = place
            .beats
            .iter()
            .filter(|beat| beat.voice == voice)
            .cloned()
            .collect();
        if beats.is_empty() {
            continue;
        }
        let stems: Vec<DrawItem> = layers
            .stems
            .iter()
            .filter(|stem| stem.voice() == Some(voice))
            .cloned()
            .collect();
        let added = techniques::draw(
            &System {
                voice,
                stems: &stems,
                bars: input.bars,
                range: range.clone(),
                beats,
                all: &place.beats,
                left,
                right,
            },
            input.links,
        );
        layers.staff_signs.extend(added.staff);
        layers.masks.extend(added.masks);
        layers.tab_signs.extend(added.tab);
        marks.extend(added.marks);
    }

    marks.extend(techniques::staff_sign_marks(&System {
        voice: 0,
        stems: &[],
        bars: input.bars,
        range: range.clone(),
        beats: Vec::new(),
        all: &place.beats,
        left,
        right,
    }));
    marks.extend(std::mem::take(&mut layers.marks));
    marks.extend(repeats::endings(input.masters, &place.spans));
    marks.extend(course::marks(input.masters, &place.spans));
    let stacked = stacking::stack(layers.obstacles(), marks);
    let frame = stacked.frame;
    layers.settle(&frame, stacked.header_rise);
    let mut staff_lines = staves::staff_lines(left, right);
    staff_lines
        .iter_mut()
        .for_each(|item| item.shift(0.0, frame.staff_shift()));
    let mut string_lines = staves::string_lines(left, right);
    string_lines
        .iter_mut()
        .chain(&mut tab_clef)
        .for_each(|item| item.shift(0.0, frame.tab_shift()));
    staves::stretch(&mut opening, &frame);

    let mut items = staff_lines;
    items.extend(string_lines);
    items.push(opening);
    items.extend(layers.barlines);
    items.extend(layers.ledgers);
    items.extend(layers.primary_beams);
    items.extend(layers.secondary_beams);
    items.extend(layers.stems);
    items.extend(layers.ties);
    items.extend(layers.masks);
    items.extend(layers.clefs);
    items.extend(layers.keys);
    items.extend(tab_clef);
    items.extend(layers.meter);
    items.extend(layers.beat_glyphs);
    items.extend(layers.numbers);
    items.extend(layers.frets);
    items.extend(layers.staff_signs);
    items.extend(layers.tab_signs);
    items.extend(layers.ghosts);
    items.extend(layers.pills);
    items.extend(layers.tempos);
    items.extend(stacked.items);
    for item in &mut items {
        item.set_track(input.track);
    }
    SystemInk {
        items,
        columns,
        frame,
        marks: stacked.boxes,
    }
}

impl Layers {
    fn add_repeat(&mut self, sign: repeats::Sign) {
        self.barlines.extend(sign.lines);
        self.beat_glyphs.extend(sign.staff_dots);
        self.tab_signs.extend(sign.tab_dots);
    }

    /// The layers that stand on the notation staff and move with it.
    fn staff(&mut self) -> [&mut Vec<DrawItem>; 10] {
        [
            &mut self.ledgers,
            &mut self.primary_beams,
            &mut self.secondary_beams,
            &mut self.stems,
            &mut self.ties,
            &mut self.clefs,
            &mut self.keys,
            &mut self.meter,
            &mut self.beat_glyphs,
            &mut self.staff_signs,
        ]
    }

    /// The layers that stand on the tab and move with it.
    fn tab(&mut self) -> [&mut Vec<DrawItem>; 3] {
        [&mut self.masks, &mut self.frets, &mut self.tab_signs]
    }

    /// What the marks have to stay clear of.
    fn obstacles(&mut self) -> Obstacles {
        let mut staff = ink::ink_of(self.staff().into_iter().flat_map(|layer| layer.iter()));
        // The fret digits stay inside their masks.
        let mut tab = ink::ink_of(self.masks.iter().chain(&self.tab_signs));
        for item in &self.ghosts {
            if let DrawItem::BarRest { .. } = item {
                staff.extend(ink::ink_of(std::iter::once(item)));
            }
            if let DrawItem::GhostRest {
                staff: over_staff,
                tab: over_tab,
                ..
            } = item
            {
                staff.push(*over_staff);
                tab.extend(*over_tab);
            }
        }
        Obstacles {
            fixed: std::mem::take(&mut self.fixed),
            header: self.headers.clone(),
            staff,
            tab,
        }
    }

    /// Move every layer to the frame's staves.
    fn settle(&mut self, frame: &SystemFrame, header_rise: f64) {
        for barline in &mut self.barlines {
            staves::stretch(barline, frame);
        }
        let staff_shift = frame.staff_shift();
        for item in self.staff().into_iter().flatten() {
            item.shift(0.0, staff_shift);
        }
        for item in [&mut self.numbers, &mut self.pills, &mut self.tempos]
            .into_iter()
            .flatten()
        {
            item.shift(0.0, staff_shift + header_rise);
        }
        for item in self.tab().into_iter().flatten() {
            item.shift(0.0, frame.tab_shift());
        }
        for item in &mut self.ghosts {
            if let DrawItem::BarRest { .. } = item {
                item.shift(0.0, staff_shift);
            }
            if let DrawItem::GhostRest {
                origin, staff, tab, ..
            } = item
            {
                origin.y += staff_shift;
                staff.at.y += staff_shift;
                if let Some(tab) = tab {
                    tab.at.y += frame.tab_shift();
                }
            }
        }
    }
}

/// Add one bar to the layers and move the placement past it.
fn emit_bar<'a>(
    input: &SystemInput<'a>,
    range: &Range<usize>,
    bar_index: usize,
    place: &mut Placement<'a>,
    layers: &mut Layers,
    columns: &mut Vec<BeatColumn>,
) {
    let bar = &input.bars[bar_index];
    let master = &input.masters[bar_index];
    let opens = bar_index == range.start;
    let first_beat = first_beat(input, bar_index);
    let header_x = if opens { place.left } else { place.cursor };
    let header = bar_header(
        bar_index,
        header_x,
        bar,
        input.masters,
        input.sections[bar_index].as_ref(),
        first_beat,
    );
    layers
        .headers
        .extend(header.bounds().map(|bounds| (bar_index, bounds)));
    layers.numbers.extend(header.numbers);
    layers.pills.extend(header.pills);
    layers.tempos.extend(header.tempo);

    let spacing = &input.spacings[bar_index];
    let bar_left = place.cursor;
    let inline = emit_bar_prefix(input, bar_index, opens, place, layers);
    place.cursor += inline + spacing.prefix + spacing.repeat_start;
    // At the system's start the bar begins after its clef, key and meter.
    let span_left = if opens { place.cursor } else { bar_left };
    if master.repeat_start && !joins_barline(input, range, bar_index) {
        let left = place.cursor - spacing.repeat_start;
        layers.add_repeat(repeats::start_after_prefix(left, first_beat));
    }
    let inside = place.cursor;
    place.cursor += spacing.lead();
    let mut xs = Vec::with_capacity(spacing.columns.len());
    for column in &spacing.columns {
        xs.push(place.cursor);
        place.cursor += place.factor * column.step;
    }
    let bar_end = place.cursor;
    let prepared = &input.prepared[bar_index];
    for (column, &x) in spacing.columns.iter().zip(&xs) {
        for (voice, beat) in column.beats.iter().enumerate() {
            if let Some(beat) = *beat {
                emit_beat(input, (bar_index, voice, beat), x, layers);
            }
        }
    }
    push_columns(input, bar_index, &xs, columns);
    push_ghosts(input, bar_index, &xs, (inside + bar_end) / 2.0, layers);
    for voice in &prepared.voices {
        let data = &bar.voices[voice.voice].beats;
        let starts = bar.voices[voice.voice].starts();
        let beat_x: Vec<f64> = voice.columns.iter().map(|&column| xs[column]).collect();
        for (index, (beat, start)) in data.iter().zip(starts).enumerate() {
            // Its time ends at the first column at or past its end, else with the bar.
            let end = start + beat.duration.length();
            let end = prepared.times.iter().position(|&time| time >= end);
            place.beats.push(PlacedBeat {
                bar: bar_index,
                voice: voice.voice,
                beat: index,
                data: beat,
                x: beat_x[index],
                end: end.map_or(bar_end, |column| xs[column]).min(place.right),
                prepared: voice.beats.get(index),
            });
        }
        let drawing = beam_draw::draw_bar(bar_index, voice, &beat_x);
        emit_tremolos(bar_index, voice, &beat_x, &drawing.stems, layers);
        layers.primary_beams.extend(drawing.primary);
        layers.secondary_beams.extend(drawing.secondary);
        layers.stems.extend(drawing.stems);
        layers
            .marks
            .extend(tuplet_marks::marks(bar_index, voice, &beat_x, bar_end));
    }
    by_notes::emit_rake_heads(bar_index, prepared, &xs, layers);
    if prepared.voices.len() > 1 {
        push_stem_signs(input, bar_index, &xs, layers);
    }
    let last_beat = prepared.voices.first().and_then(|voice| {
        let beat = voice.beats.len().checked_sub(1)?;
        Some(beat_address(voice.voice, bar_index, beat))
    });
    place.cursor += spacing.repeat_end;
    emit_closing(
        input,
        range,
        bar_index,
        place,
        layers,
        (span_left, last_beat),
    );
}

/// The accents and staccato of voices that share a bar, once every stem and tremolo of the
/// bar stands.
fn push_stem_signs(input: &SystemInput<'_>, bar_index: usize, xs: &[f64], layers: &mut Layers) {
    let prepared = &input.prepared[bar_index];
    for voice in &prepared.voices {
        let beat_x: Vec<f64> = voice.columns.iter().map(|&column| xs[column]).collect();
        let data = &input.bars[bar_index].voices[voice.voice].beats;
        let stems: Vec<DrawItem> = layers
            .stems
            .iter()
            .filter(|stem| stem.voice() == Some(voice.voice))
            .filter(|stem| matches!(stem, DrawItem::Line { address: Some(at), .. } if at.bar == bar_index))
            .cloned()
            .collect();
        emit_stem_signs(bar_index, (prepared, voice), data, &beat_x, &stems, layers);
    }
}

/// What the bar's number and signs stand for: the first beat of its first voice with beats.
fn first_beat(input: &SystemInput<'_>, bar_index: usize) -> Option<Address> {
    let voice = input.prepared[bar_index].voices.first()?;
    Some(beat_address(voice.voice, bar_index, 0))
}

/// Where each beat of each voice stands, and where a short voice takes its next one.
fn push_columns(
    input: &SystemInput<'_>,
    bar_index: usize,
    xs: &[f64],
    columns: &mut Vec<BeatColumn>,
) {
    let count = if input.voices_enabled {
        MAX_VOICES as usize
    } else {
        1
    };
    let prepared = &input.prepared[bar_index];
    let meter = input.masters[bar_index].meter.length();
    for voice in 0..count {
        let data = input.bars[bar_index].voices.get(voice);
        let length = data.map_or(tabslinger_core::Fraction::ZERO, Voice::length);
        let mut column = |beat, x| {
            columns.push(BeatColumn {
                bar: bar_index,
                voice,
                beat,
                x,
            });
        };
        let placed = prepared.voice(voice);
        let beats = placed.map_or(&[][..], |placed| &placed.columns);
        for (beat, &at) in beats.iter().enumerate() {
            column(beat, xs[at]);
        }
        if length < meter {
            column(beats.len(), xs[prepared.column_at(length)]);
        }
    }
}

/// What stands for the time a voice is missing: a ghost rest, or a whole-bar rest at
/// `middle` when the voice has no beats.
fn push_ghosts(
    input: &SystemInput<'_>,
    bar_index: usize,
    xs: &[f64],
    middle: f64,
    layers: &mut Layers,
) {
    let bar = &input.bars[bar_index];
    let meter = input.masters[bar_index].meter;
    let prepared = &input.prepared[bar_index];
    for voice in shown_voices(bar) {
        if bar.voices[voice].beats.is_empty() {
            layers.ghosts.push(bar_rest(bar_index, voice, middle));
            continue;
        }
        let column = prepared.column_at(bar.voices[voice].length());
        layers.ghosts.extend(ghost_rest(
            bar_index,
            (voice, column),
            bar,
            meter,
            prepared,
            xs[column],
        ));
    }
}

/// The key signature and meter before a bar's first column. Returns the width a key change
/// takes inside the system.
fn emit_bar_prefix(
    input: &SystemInput<'_>,
    bar_index: usize,
    opens: bool,
    place: &Placement<'_>,
    layers: &mut Layers,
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
            .extend(prefix::meter_digits(T, box_x, master.meter));
    }
    inline
}

/// The fret numbers, ledger lines and glyphs of one beat in the column at `x`.
fn emit_beat(
    input: &SystemInput<'_>,
    (bar_index, voice, beat_index): (usize, usize, usize),
    x: f64,
    layers: &mut Layers,
) {
    let beat: &Beat = &input.bars[bar_index].voices[voice].beats[beat_index];
    let Some(prepared) = input.prepared[bar_index].beat(voice, beat_index) else {
        return;
    };
    emit_notes(
        beat.content.notes(),
        beat_address(voice, bar_index, beat_index),
        (x, prepared.tab_dx),
        &mut layers.masks,
        &mut layers.frets,
    );
    prepared.push_ledgers(bar_index, beat_index, x, &mut layers.ledgers);
    prepared.push_glyphs(bar_index, beat_index, x, &mut layers.beat_glyphs);
    emit_signs(prepared, x, (bar_index, beat_index), layers);
    emit_grace(beat, prepared, x, (bar_index, beat_index), layers);
    emit_rake(prepared, x, (bar_index, beat_index), layers);
}
