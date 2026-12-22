//! The signs that stand once for the whole staff: pick strokes over the tab, barres with their
//! dashed line, and octave signs over or under the notation staff.

use std::ops::Range;

use tabslinger_core::{Address, Bar, Ottava, Strum};

use crate::beams::beat_address;
use crate::bravura;
use crate::draw_item::{DrawItem, Point, TextRole};
use crate::stacking::{Mark, MarkClass};
use crate::techniques::{PlacedBeat, System, line};
use crate::text_width::text_width;

#[cfg(test)]
mod tests;

const LINE_THICKNESS: f64 = 0.13;
const DASH: (f64, f64) = (0.5, 0.38);
const HOOK: f64 = 0.65;
const WORD_GAP: f64 = 0.4;
const SHORTEST_LINE: f64 = 0.8;
/// How far a sign that goes on runs short of the system's end.
const BREAK_GAP: f64 = 0.4;
/// The barre's word, as "P.M." is written.
const WORD_SIZE: f64 = 1.25;
const WORD_BOX: f64 = 1.25;
/// Baseline above the bottom of a barre's box, and its dashed line above the baseline.
const WORD_DESCENT: f64 = 0.25;
const LINE_LIFT: f64 = 0.4;
/// The height of the octave glyphs, their baseline above the bottom of the box included.
const OTTAVA_BOX: f64 = 1.95;
const OTTAVA_DESCENT: f64 = 0.06;
/// The dashed line of an octave sign under the top of its box.
const OTTAVA_LINE: f64 = 0.35;
const PICK_SCALE: f64 = 0.75;
const PICK_BOX: f64 = 1.5;

/// A place where something starts in any voice: its bar and time, its column and where the
/// time of the sign there ends.
struct Column {
    bar: usize,
    x: f64,
    end: f64,
    address: Address,
}

/// Neighbouring columns that carry the same sign.
struct Run<'a, V> {
    value: V,
    columns: &'a [(Column, Option<V>)],
    /// The sign is also on the beat before this system's first, or after its last.
    from_before: bool,
    goes_on: bool,
}

/// The staff signs of the system whose beats of every voice are `beats`.
pub(crate) fn marks(system: &System<'_>) -> Vec<Mark> {
    let mut marks = pick_strokes(system);
    let barres = columns(system, Bar::barre_at);
    for run in runs(system, &barres, Bar::barre_at) {
        marks.push(barre(system, &run, run.value.label()));
    }
    let octaves = columns(system, Bar::octave_at);
    for run in runs(system, &octaves, Bar::octave_at) {
        marks.push(octave(system, &run, run.value));
    }
    marks
}

/// The columns of the system in time order, with the sign that holds at each.
fn columns<V: Copy>(
    system: &System<'_>,
    at: impl Fn(&Bar, tabslinger_core::Fraction) -> Option<V>,
) -> Vec<(Column, Option<V>)> {
    let mut starts: Vec<(usize, tabslinger_core::Fraction, &PlacedBeat<'_>)> = system
        .all
        .iter()
        .map(|beat| {
            let voice = &system.bars[beat.bar].voices[beat.voice];
            (beat.bar, voice.starts()[beat.beat], beat)
        })
        .collect();
    starts.sort_by_key(|&(bar, start, beat)| (bar, start, beat.voice));
    starts
        .chunk_by(|a, b| (a.0, a.1) == (b.0, b.1))
        .map(|together| {
            let (bar, start, first) = together[0];
            let end = together.iter().map(|&(_, _, beat)| beat.end);
            let column = Column {
                bar,
                x: first.x,
                end: end.fold(first.x, f64::max),
                address: beat_address(first.voice, bar, first.beat),
            };
            (column, at(&system.bars[bar], start))
        })
        .collect()
}

fn runs<'a, V: Copy + PartialEq>(
    system: &System<'_>,
    columns: &'a [(Column, Option<V>)],
    at: impl Fn(&Bar, tabslinger_core::Fraction) -> Option<V>,
) -> Vec<Run<'a, V>> {
    let Range { start, end } = system.range.clone();
    let before = start
        .checked_sub(1)
        .and_then(|bar| system.bars.get(bar))
        .and_then(|bar| {
            let last = bar.voices.iter().filter_map(|voice| voice.starts().pop());
            at(bar, last.max()?)
        });
    let after = system
        .bars
        .get(end)
        .and_then(|bar| at(bar, tabslinger_core::Fraction::ZERO));
    let mut first = 0;
    columns
        .chunk_by(|a, b| a.1 == b.1)
        .filter_map(|chunk| {
            let from = first;
            first += chunk.len();
            let value = chunk[0].1?;
            Some(Run {
                value,
                columns: chunk,
                from_before: from == 0 && before == Some(value),
                goes_on: first == columns.len() && after == Some(value),
            })
        })
        .collect()
}

/// Where the sign of a run stands: its left edge, and the dashed line when there is room.
struct Extent {
    left: f64,
    right: f64,
    line: Option<(f64, f64)>,
}

fn extent<V>(system: &System<'_>, run: &Run<'_, V>, width: f64) -> Extent {
    let first = &run.columns[0].0;
    let last = &run.columns[run.columns.len() - 1].0;
    let left = system.fit(first.x - 1.0, width);
    let start = left + width + WORD_GAP;
    let reach = if run.goes_on {
        system.right - BREAK_GAP
    } else if run.columns.len() > 1 {
        last.x + 0.9
    } else {
        last.end - 1.2
    };
    let lined = reach - start >= SHORTEST_LINE;
    Extent {
        left,
        right: if lined { reach } else { left + width },
        line: lined.then_some((start, reach)),
    }
}

/// The dashed line at `y`, with a hook of `hook` at its end unless the sign goes on.
fn dashed(extent: &Extent, y: f64, hook: Option<f64>, address: Option<Address>) -> Vec<DrawItem> {
    let Some((from, to)) = extent.line else {
        return Vec::new();
    };
    let mut items = vec![line(
        Point { x: from, y },
        Point { x: to, y },
        LINE_THICKNESS,
        Some(DASH),
        address,
    )];
    items.extend(hook.map(|hook| {
        line(
            Point { x: to, y },
            Point { x: to, y: y + hook },
            LINE_THICKNESS,
            None,
            address,
        )
    }));
    items
}

fn barre<V>(system: &System<'_>, run: &Run<'_, V>, label: String) -> Mark {
    let label = if run.from_before {
        format!("({label})")
    } else {
        label
    };
    let role = TextRole::BoldItalic;
    let extent = extent(system, run, text_width(role, &label, WORD_SIZE));
    let first = &run.columns[0].0;
    let address = Some(first.address);
    let hook = (!run.goes_on).then_some(HOOK);
    Mark {
        class: MarkClass::Barre,
        left: extent.left,
        right: extent.right,
        height: WORD_BOX,
        bar: first.bar,
        beat: first.address.beat,
        draw: Box::new(move |bottom| {
            let baseline = bottom - WORD_DESCENT;
            let mut items = vec![DrawItem::Text {
                at: Point {
                    x: extent.left,
                    y: baseline,
                },
                role,
                value: label,
                size: WORD_SIZE,
                address,
            }];
            items.extend(dashed(&extent, baseline - LINE_LIFT, hook, address));
            items
        }),
    }
}

/// The glyph of an octave sign and its width.
fn ottava_glyph(sign: Ottava) -> (char, f64) {
    match sign {
        Ottava::Up8 => ('\u{E511}', 3.54),
        Ottava::Down8 => ('\u{E51C}', 3.184),
        Ottava::Up15 => ('\u{E515}', 5.26),
        Ottava::Down15 => ('\u{E51D}', 4.928),
    }
}

fn octave<V>(system: &System<'_>, run: &Run<'_, V>, sign: Ottava) -> Mark {
    let (codepoint, width) = ottava_glyph(sign);
    let extent = extent(system, run, width);
    let first = &run.columns[0].0;
    let address = Some(first.address);
    let goes_on = run.goes_on;
    let above = sign.is_above();
    Mark {
        class: if above {
            MarkClass::OttavaAbove
        } else {
            MarkClass::OttavaBelow
        },
        left: extent.left,
        right: extent.right,
        height: OTTAVA_BOX,
        bar: first.bar,
        beat: first.address.beat,
        // A mark above its staff is given its bottom, one below its top.
        draw: Box::new(move |edge| {
            let top = if above { edge - OTTAVA_BOX } else { edge };
            let baseline = top + OTTAVA_BOX - OTTAVA_DESCENT;
            let (y, hook) = if above {
                (top + OTTAVA_LINE, HOOK)
            } else {
                (baseline - OTTAVA_LINE, -HOOK)
            };
            let mut items = vec![DrawItem::Glyph {
                origin: Point {
                    x: extent.left,
                    y: baseline,
                },
                codepoint,
                em: bravura::EM,
                address,
            }];
            items.extend(dashed(&extent, y, (!goes_on).then_some(hook), address));
            items
        }),
    }
}

/// The down and up bow signs over the columns, each direction once however many voices
/// write it.
fn pick_strokes(system: &System<'_>) -> Vec<Mark> {
    let mut seen: Vec<(f64, Strum)> = Vec::new();
    system
        .all
        .iter()
        .filter_map(|beat| {
            let direction = beat.data.marks.played_pick_stroke()?;
            if seen
                .iter()
                .any(|&(x, other)| other == direction && (x - beat.x).abs() < 1e-9)
            {
                return None;
            }
            seen.push((beat.x, direction));
            let (codepoint, width) = match direction {
                Strum::Down => ('\u{E610}', 1.248),
                Strum::Up => ('\u{E612}', 0.996),
            };
            let width = width * PICK_SCALE;
            let left = system.fit(beat.x - width / 2.0, width);
            let address = Some(beat.address());
            Some(Mark {
                class: MarkClass::PickStroke,
                left,
                right: left + width,
                height: PICK_BOX,
                bar: beat.bar,
                beat: beat.beat,
                draw: Box::new(move |bottom| {
                    vec![DrawItem::Glyph {
                        origin: Point { x: left, y: bottom },
                        codepoint,
                        em: bravura::EM * PICK_SCALE,
                        address,
                    }]
                }),
            })
        })
        .collect()
}
