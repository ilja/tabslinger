//! Marks that run over neighbouring beats as one: palm mute, let ring, vibrato and hairpins.

use tabslinger_core::{Beat, Hairpin, Swell, Vibrato};

use crate::draw_item::{DrawItem, Point, TextRole};
use crate::rake::half_width as rake_half_width;
use crate::stacking::{Mark, MarkClass};
use crate::techniques::gestures::said_below;
use crate::techniques::labels::{DYNAMIC_BOX, dynamic_width};
use crate::techniques::{Ink, PlacedBeat, System, line};
use crate::text_width::text_width;

const LINE_THICKNESS: f64 = 0.13;
const DASH: (f64, f64) = (0.5, 0.38);
const HOOK: f64 = 0.65;
const WORD_SIZE: f64 = 1.25;
const WORD_BOX: f64 = 1.25;
/// Baseline above the bottom of a line's box, and the dashed line above the baseline.
const WORD_DESCENT: f64 = 0.25;
const LINE_LIFT: f64 = 0.4;
/// Gap between the word and its line, and the shortest line worth drawing.
const WORD_GAP: f64 = 0.4;
const SHORTEST_LINE: f64 = 0.8;
/// Half the height of a swell's wedge, and its box.
const SWELL_OPENING: f64 = 0.6;
const SWELL_BOX: f64 = 1.3;
/// Half the opening of a hairpin, and its middle line under the top of its box.
const OPENING: f64 = 0.62;
const HAIRPIN_MIDDLE: f64 = 1.3;
const HAIRPIN_THICKNESS: f64 = 0.16;
/// How far a mark that goes on runs short of the system's end.
const BREAK_GAP: f64 = 0.4;

/// Neighbouring beats that share a mark, from `first` to `last` of the system's beats.
struct Run {
    first: usize,
    last: usize,
    /// The mark is also on the beat before this system's first, or after its last.
    from_before: bool,
    goes_on: bool,
}

pub(crate) fn draw(system: &System<'_>, ink: &mut Ink) {
    for run in runs(system, |beat| any_note(beat, |marks| marks.palm_mute)) {
        ink.marks.push(dashed(
            system,
            &run,
            MarkClass::PalmMute,
            "P.M.",
            TextRole::BoldItalic,
        ));
    }
    for run in runs(system, |beat| any_note(beat, |marks| marks.let_ring)) {
        ink.marks.push(dashed(
            system,
            &run,
            MarkClass::LetRing,
            "let ring",
            TextRole::Italic,
        ));
    }
    for beat in &system.beats {
        ink.marks.extend(rake(system, beat));
    }
    for width in [Vibrato::Slight, Vibrato::Wide] {
        for run in runs(system, |beat| {
            any_note(beat, |marks| marks.vibrato == Some(width))
        }) {
            ink.marks.push(wiggle(system, &run, width));
        }
    }
    for shape in [Swell::In, Swell::Out, Swell::Both] {
        for run in runs(system, |beat| beat.marks.swell == Some(shape)) {
            let first = &system.beats[run.first];
            if !said_below(system, first, |marks| marks.swell.is_some()) {
                ink.marks.push(swell(system, &run, shape));
            }
        }
    }
    for shape in [Hairpin::Crescendo, Hairpin::Diminuendo] {
        for run in runs(system, |beat| beat.marks.hairpin == Some(shape)) {
            ink.marks.push(hairpin(system, &run, shape));
        }
    }
}

fn any_note(beat: &Beat, has: impl Fn(tabslinger_core::NoteMarks) -> bool) -> bool {
    beat.content.notes().any(|note| has(note.marks))
}

fn runs(system: &System<'_>, marked: impl Fn(&Beat) -> bool) -> Vec<Run> {
    let beats = &system.beats;
    let mut runs: Vec<Run> = Vec::new();
    for (index, beat) in beats.iter().enumerate() {
        if !marked(beat.data) {
            continue;
        }
        match runs.last_mut() {
            Some(run) if run.last + 1 == index && follows(system, &beats[index - 1], beat) => {
                run.last = index;
            }
            _ => runs.push(Run {
                first: index,
                last: index,
                from_before: false,
                goes_on: false,
            }),
        }
    }
    for run in &mut runs {
        let first = &beats[run.first];
        let last = &beats[run.last];
        run.from_before = first.bar == system.range.start
            && first.beat == 0
            && last_beat_of(system, first.bar.wrapping_sub(1)).is_some_and(&marked);
        run.goes_on = last.bar + 1 == system.range.end
            && is_last_of_its_bar(system, last)
            && first_beat_of(system, system.range.end).is_some_and(&marked);
    }
    runs
}

fn first_beat_of<'a>(system: &System<'a>, bar: usize) -> Option<&'a Beat> {
    system.beats_of(bar).first()
}

fn last_beat_of<'a>(system: &System<'a>, bar: usize) -> Option<&'a Beat> {
    system.beats_of(bar).last()
}

fn is_last_of_its_bar(system: &System<'_>, beat: &PlacedBeat<'_>) -> bool {
    beat.beat + 1 == system.beats_of(beat.bar).len()
}

fn follows(system: &System<'_>, before: &PlacedBeat<'_>, after: &PlacedBeat<'_>) -> bool {
    if before.bar == after.bar {
        before.beat + 1 == after.beat
    } else {
        before.bar + 1 == after.bar && after.beat == 0 && is_last_of_its_bar(system, before)
    }
}

/// "P.M." or "let ring" with a dashed line to the last beat.
fn dashed(system: &System<'_>, run: &Run, class: MarkClass, word: &str, role: TextRole) -> Mark {
    let first = &system.beats[run.first];
    let last = &system.beats[run.last];
    let word = if run.from_before {
        format!("({word})")
    } else {
        word.to_string()
    };
    let width = text_width(role, &word, WORD_SIZE);
    let left = system.fit(first.x - 1.0, width);
    let line_start = left + width + WORD_GAP;
    let reach = if run.goes_on {
        system.right - BREAK_GAP
    } else {
        last.x + last.half_mask() + 0.1
    };
    let lined = (run.goes_on || run.last > run.first) && reach - line_start >= SHORTEST_LINE;
    let right = if lined { reach } else { left + width };
    let hooked = !run.goes_on;
    let address = Some(first.address());
    Mark {
        class,
        left,
        right,
        height: WORD_BOX,
        bar: first.bar,
        beat: first.beat,
        draw: Box::new(move |bottom| {
            let baseline = bottom - WORD_DESCENT;
            let y = baseline - LINE_LIFT;
            let mut items = vec![DrawItem::Text {
                at: Point {
                    x: left,
                    y: baseline,
                },
                role,
                value: word,
                size: WORD_SIZE,
                address,
            }];
            if lined {
                items.push(line(
                    Point { x: line_start, y },
                    Point { x: right, y },
                    LINE_THICKNESS,
                    Some(DASH),
                    address,
                ));
                if hooked {
                    items.push(line(
                        Point { x: right, y },
                        Point {
                            x: right,
                            y: y + HOOK,
                        },
                        LINE_THICKNESS,
                        None,
                        address,
                    ));
                }
            }
            items
        }),
    }
}

/// "rake" with a dashed line from before the first x up to the note.
fn rake(system: &System<'_>, beat: &PlacedBeat<'_>) -> Option<Mark> {
    let first_x = beat.x + beat.prepared?.rake.first()?.dx - rake_half_width();
    let width = text_width(TextRole::BoldItalic, "rake", WORD_SIZE);
    // The word starts over the first x, or further left where the line needs that room.
    let start = first_x.min(beat.x - width - WORD_GAP - SHORTEST_LINE);
    let left = system.fit(start, width + WORD_GAP + SHORTEST_LINE);
    let line_start = left + width + WORD_GAP;
    let right = beat.x.max(line_start + SHORTEST_LINE);
    let address = Some(beat.address());
    Some(Mark {
        class: MarkClass::Rake,
        left,
        right,
        height: WORD_BOX,
        bar: beat.bar,
        beat: beat.beat,
        draw: Box::new(move |bottom| {
            let baseline = bottom - WORD_DESCENT;
            let y = baseline - LINE_LIFT;
            vec![
                DrawItem::Text {
                    at: Point {
                        x: left,
                        y: baseline,
                    },
                    role: TextRole::BoldItalic,
                    value: "rake".to_string(),
                    size: WORD_SIZE,
                    address,
                },
                line(
                    Point { x: line_start, y },
                    Point { x: right, y },
                    LINE_THICKNESS,
                    Some(DASH),
                    address,
                ),
                line(
                    Point { x: right, y },
                    Point {
                        x: right,
                        y: y + HOOK,
                    },
                    LINE_THICKNESS,
                    None,
                    address,
                ),
            ]
        }),
    })
}

/// Wiggles from the first note to the end of the last one's time.
fn wiggle(system: &System<'_>, run: &Run, vibrato: Vibrato) -> Mark {
    let first = &system.beats[run.first];
    let last = &system.beats[run.last];
    let (codepoint, advance, height) = match vibrato {
        Vibrato::Slight => ('\u{EAB2}', 0.608, 0.6),
        Vibrato::Wide => ('\u{EAB3}', 0.82, 1.0),
    };
    let start = first.x - first.half_mask();
    let reach = if run.goes_on {
        system.right - BREAK_GAP
    } else {
        last.end - 0.9
    };
    let count = ((reach - start) / advance).floor().max(4.0);
    let width = count * advance;
    let left = system.fit(start, width);
    let address = (run.first == run.last)
        .then(|| {
            first
                .notes()
                .iter()
                .find(|note| note.marks.vibrato.is_some())
                .and_then(|note| first.note_address(note.string))
        })
        .flatten()
        .or_else(|| Some(first.address()));
    Mark {
        class: MarkClass::Vibrato,
        left,
        right: left + width,
        height,
        bar: first.bar,
        beat: first.beat,
        draw: Box::new(move |bottom| {
            (0..count as u32)
                .map(|index| DrawItem::Glyph {
                    origin: Point {
                        x: left + 0.06 + f64::from(index) * advance,
                        y: bottom - 0.08,
                    },
                    codepoint,
                    em: crate::bravura::EM,
                    address,
                })
                .collect()
        }),
    }
}

/// A wedge under the staff that opens or closes over the beats.
fn hairpin(system: &System<'_>, run: &Run, shape: Hairpin) -> Mark {
    let first = &system.beats[run.first];
    let last = &system.beats[run.last];
    let start = first.data.marks.dynamic.map_or(first.x - 0.6, |dynamic| {
        first.x + dynamic_width(dynamic) / 2.0 + 0.4
    });
    let after = system.beats.get(run.last + 1);
    let reach = if run.goes_on {
        system.right - BREAK_GAP
    } else if let Some((beat, dynamic)) =
        after.and_then(|beat| Some((beat, beat.data.marks.dynamic?)))
    {
        beat.x - dynamic_width(dynamic) / 2.0 - 0.5
    } else {
        last.end - 1.2
    };
    let width = (reach - start).max(2.0);
    let left = system.fit(start, width);
    let right = left + width;
    let address = Some(first.address());
    // Half openings at the two ends; a wedge that continues stays partly open.
    let (from, to) = match shape {
        Hairpin::Crescendo => (if run.from_before { OPENING / 2.0 } else { 0.0 }, OPENING),
        Hairpin::Diminuendo => (OPENING, if run.goes_on { OPENING / 2.0 } else { 0.0 }),
    };
    Mark {
        class: MarkClass::Dynamic,
        left,
        right,
        height: DYNAMIC_BOX,
        bar: first.bar,
        beat: first.beat,
        draw: Box::new(move |top| {
            let middle = top + HAIRPIN_MIDDLE;
            [-1.0, 1.0]
                .map(|side| {
                    line(
                        Point {
                            x: left,
                            y: middle + side * from,
                        },
                        Point {
                            x: right,
                            y: middle + side * to,
                        },
                        HAIRPIN_THICKNESS,
                        None,
                        address,
                    )
                })
                .to_vec()
        }),
    }
}

/// The closed wedge of the volume knob over the tab: thin where it is silent.
fn swell(system: &System<'_>, run: &Run, shape: Swell) -> Mark {
    let first = &system.beats[run.first];
    let last = &system.beats[run.last];
    let start = first.x - 0.6;
    let reach = if run.goes_on {
        system.right - BREAK_GAP
    } else {
        last.end - 1.0
    };
    let width = (reach - start).max(2.0);
    let left = system.fit(start, width);
    let right = left + width;
    // (x, half height) along the wedge.
    let half = SWELL_OPENING;
    let cut = |carried: bool| if carried { half / 2.0 } else { 0.0 };
    let profile: Vec<(f64, f64)> = match shape {
        Swell::In => vec![(left, cut(run.from_before)), (right, half)],
        Swell::Out => vec![(left, half), (right, cut(run.goes_on))],
        // Across a system break it closes on the far side of the break.
        Swell::Both if run.from_before && !run.goes_on => vec![(left, half), (right, 0.0)],
        Swell::Both if run.goes_on && !run.from_before => vec![(left, 0.0), (right, half)],
        Swell::Both => vec![
            (left, cut(run.from_before)),
            (left + width / 2.0, half),
            (right, cut(run.goes_on)),
        ],
    };
    let address = Some(first.address());
    Mark {
        class: MarkClass::Swell,
        left,
        right,
        height: SWELL_BOX,
        bar: first.bar,
        beat: first.beat,
        draw: Box::new(move |bottom| {
            let middle = bottom - SWELL_BOX / 2.0;
            let above = profile.iter().map(|&(x, half)| Point {
                x,
                y: middle - half,
            });
            let below = profile.iter().rev().map(|&(x, half)| Point {
                x,
                y: middle + half,
            });
            let mut outline = above.chain(below);
            let start = outline.next().expect("two points at least");
            let segments = outline
                .chain([start])
                .map(crate::draw_item::Segment::Line)
                .collect();
            vec![DrawItem::Stroke {
                start,
                segments,
                thickness: HAIRPIN_THICKNESS,
                dash: None,
                address,
            }]
        }),
    }
}
