//! Painting one system: both staves, the left prefix and every bar.

use std::ops::Range;

use tabslinger_core::{Address, Bar, Beat, MasterBar};

use crate::bar_header::bar_header;
use crate::beam_draw;
use crate::beams::whole_address;
use crate::beat_spacing::BarSpacing;
use crate::draw_item::{Bounds, DrawItem, Point};
use crate::frame::SystemFrame;
use crate::fret_text::emit_notes;
use crate::grace::{self, MainNote};
use crate::ink;
use crate::marks::SectionMark;
use crate::metrics::T;
use crate::notation::{PreparedBar, PreparedBeat};
use crate::note_signs;
use crate::overlays;
use crate::prefix;
use crate::repeats::{self, BarSpan};
use crate::score_layout::BeatColumn;
use crate::stacking::{self, Mark, MarkBox, MarkClass, Obstacles};
use crate::staves;
use crate::techniques::{self, Link, PlacedBeat, System};
use crate::ties;
use crate::tuplet_marks;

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
    layers.ties = ties::tie_items(input.bars, input.prepared, range.clone(), &columns, right);
    layers.clefs = vec![staves::guitar_clef(left)];
    layers
        .clefs
        .extend(prefix::opening_key(left, T, &opening_signs));
    let mut tab_clef = vec![staves::tab_clef(left)];
    let opens_on = beats(&input.bars[range.start])
        .first()
        .map(|_| whole_address(range.start, 0));
    let mut opening = staves::opening_barline(left, opens_on);

    let added = techniques::draw(
        &System {
            stems: &layers.stems,
            bars: input.bars,
            range: range.clone(),
            beats: place.beats,
            left,
            right,
        },
        input.links,
    );
    layers.staff_signs.extend(added.staff);
    layers.masks.extend(added.masks);
    layers.tab_signs.extend(added.tab);

    let mut marks = std::mem::take(&mut layers.marks);
    marks.extend(repeats::endings(input.masters, &place.spans));
    marks.extend(added.marks);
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
            if let DrawItem::GhostRest {
                staff: over_staff,
                tab: over_tab,
                ..
            } = item
            {
                staff.push(*over_staff);
                tab.push(*over_tab);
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
            if let DrawItem::GhostRest {
                origin, staff, tab, ..
            } = item
            {
                origin.y += staff_shift;
                staff.at.y += staff_shift;
                tab.at.y += frame.tab_shift();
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
    layers
        .headers
        .extend(header.bounds().map(|bounds| (bar_index, bounds)));
    layers.numbers.extend(header.numbers);
    layers.pills.extend(header.pill);
    layers.tempos.extend(header.tempo);

    let spacing = &input.spacings[bar_index];
    let bar_left = place.cursor;
    let inline = emit_bar_prefix(input, bar_index, opens, place, layers, first_beat);
    place.cursor += inline + spacing.prefix + spacing.repeat_start;
    // At the system's start the bar begins after its clef, key and meter.
    let span_left = if opens { place.cursor } else { bar_left };
    if master.repeat_start && !joins_barline(input, range, bar_index) {
        let left = place.cursor - spacing.repeat_start;
        layers.add_repeat(repeats::start_after_prefix(left, first_beat));
    }
    place.cursor += spacing.lead();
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
                place.beats.push(PlacedBeat {
                    bar: bar_index,
                    beat: beat_index,
                    data: &beats(&input.bars[bar_index])[beat_index],
                    x,
                    end: (x + place.factor * column.step).min(place.right),
                    prepared: input.prepared[bar_index].beats.get(beat_index),
                });
            }
            None => layers
                .ghosts
                .extend(overlays::ghost_rest(bar_index, bar, master.meter, x)),
        }
        place.cursor += place.factor * column.step;
    }
    if let Some(prepared_bar) = input.prepared.get(bar_index) {
        let drawing = beam_draw::draw_bar(bar_index, prepared_bar, &beat_x);
        emit_tremolos(bar_index, prepared_bar, &beat_x, &drawing.stems, layers);
        layers.primary_beams.extend(drawing.primary);
        layers.secondary_beams.extend(drawing.secondary);
        layers.stems.extend(drawing.stems);
        layers
            .marks
            .extend(tuplet_marks::marks(bar_index, prepared_bar, &beat_x));
    }
    let last_beat = bar_beats
        .len()
        .checked_sub(1)
        .map(|beat| whole_address(bar_index, beat));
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

/// Whether the repeat start of bar `bar_index` shares the barline before it.
fn joins_barline(input: &SystemInput<'_>, range: &Range<usize>, bar_index: usize) -> bool {
    if bar_index == range.start || !input.masters[bar_index].repeat_start {
        return false;
    }
    let before = prefix::key_before(input.masters, bar_index);
    let key = input.masters[bar_index].key;
    input.spacings[bar_index].prefix == 0.0 && prefix::key_room(before, key).inline == 0.0
}

/// The barline that closes a bar, with the repeat signs that meet there.
fn emit_closing(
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
        // The thick line of a system's end stays within its staff lines.
        let x = if last {
            end_x - repeats::END_OVERHANG
        } else {
            end_x
        };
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

/// The key signature and meter before a bar's first column. Returns the width a key change
/// takes inside the system.
fn emit_bar_prefix(
    input: &SystemInput<'_>,
    bar_index: usize,
    opens: bool,
    place: &Placement<'_>,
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
        emit_signs(prepared, x, (bar_index, beat_index), layers);
        emit_grace(beat, prepared, x, (bar_index, beat_index), layers);
    }
}

fn emit_grace(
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
fn emit_tremolos(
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
fn emit_signs(prepared: &PreparedBeat, x: f64, (bar, beat): (usize, usize), layers: &mut Layers) {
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

fn beats(bar: &Bar) -> &[Beat] {
    bar.voices
        .first()
        .map_or(&[][..], |voice| voice.beats.as_slice())
}
