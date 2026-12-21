use std::ops::Range;

use tabslinger_core::{Address, Bar, Beat, MasterBar, Note};

use super::{SystemInput, emit_system};
use crate::beat_spacing::BarSpacing;
use crate::beat_spacing::{LEAD, space_bar};
use crate::bravura;
use crate::draw_item::{DrawItem, LineRole, Point, TextRole};
use crate::metrics::*;
use crate::notation::PreparedBar;
use crate::notation::prepare_bar;
use crate::prefix;
use crate::prefix::bar_prefixes;
use tabslinger_core::{BeatContent, Duration, Fraction, Fret, Key, TimeSignature, Tuning, Voice};

const KEY: Key = Key::E_MINOR;

fn note(string: u8, fret: Fret) -> Note {
    Note::new(string, fret)
}

fn chord(notes: &[(u8, Fret)]) -> BeatContent {
    let mut iter = notes.iter().map(|&(string, fret)| note(string, fret));
    let first = iter.next().unwrap();
    BeatContent::Notes {
        first,
        others: iter.collect(),
    }
}

fn beat(denominator: i64, content: BeatContent) -> Beat {
    Beat {
        duration: Duration::plain(denominator),
        content,
        marks: Default::default(),
    }
}

fn bar(beats: Vec<Beat>) -> Bar {
    Bar {
        voices: vec![Voice { beats }],
    }
}

fn meter(numerator: u8, denominator: u8) -> TimeSignature {
    TimeSignature {
        numerator,
        denominator,
    }
}

/// Master bars in `KEY` with these meters.
fn masters_with(meters: impl IntoIterator<Item = TimeSignature>) -> Vec<MasterBar> {
    meters
        .into_iter()
        .map(|meter| MasterBar {
            meter,
            ..crate::test_song::masters(1)[0].clone()
        })
        .collect()
}

fn common(bars: &[Bar]) -> Vec<MasterBar> {
    crate::test_song::masters(bars.len())
}

fn natural_width(spacings: &[BarSpacing]) -> f64 {
    reserve() + spacings.iter().map(BarSpacing::natural).sum::<f64>()
}

fn reserve() -> f64 {
    prefix::key_room(KEY, KEY).opening
}

fn emit_with(masters: &[MasterBar], bars: &[Bar], range: Range<usize>, left: f64) -> Vec<DrawItem> {
    let prepared: Vec<PreparedBar> = bars
        .iter()
        .zip(masters)
        .map(|(bar, master)| prepare_bar(bar, master.meter, Tuning::STANDARD, KEY))
        .collect();
    let spacings: Vec<BarSpacing> = bars
        .iter()
        .zip(masters)
        .zip(bar_prefixes(masters))
        .zip(&prepared)
        .map(|(((bar, master), prefix), prepared)| space_bar(bar, master.meter, prefix, prepared))
        .collect();
    let width = natural_width(&spacings[range.clone()]);
    let input = SystemInput {
        track: 0,
        voices_enabled: false,
        masters,
        bars,
        spacings: &spacings,
        prepared: &prepared,
        sections: &vec![None; bars.len()],
        links: &[],
    };
    emit_system(&input, range, left, width, 1.0).items
}

fn emit(bars: &[Bar], left: f64) -> Vec<DrawItem> {
    emit_with(&common(bars), bars, 0..bars.len(), left)
}

fn string_y(string: u8) -> f64 {
    TOP + (string as f64 - 1.0) * TAB_STEP
}

fn addr(bar: usize, beat: usize, string: Option<u8>) -> Address {
    Address {
        track: 0,
        bar,
        voice: 0,
        beat,
        string,
    }
}

fn from(item: &DrawItem) -> Point {
    match item {
        DrawItem::Line { from, .. } => *from,
        _ => panic!("expected a line"),
    }
}

fn barline_items(items: &[DrawItem]) -> Vec<&DrawItem> {
    items
        .iter()
        .filter(|item| {
            matches!(
                item,
                DrawItem::Line {
                    role: LineRole::Barline,
                    ..
                }
            )
        })
        .collect()
}

fn closing_xs(items: &[DrawItem]) -> Vec<f64> {
    barline_items(items)
        .into_iter()
        .map(from)
        .filter(|point| point.y == T)
        .map(|point| point.x)
        .skip(1)
        .collect()
}

fn is_meter_digit(item: &DrawItem) -> bool {
    matches!(
        item,
        DrawItem::Glyph { codepoint, .. } if ('\u{E080}'..='\u{E089}').contains(codepoint)
    )
}

fn meter_digits(items: &[DrawItem]) -> Vec<(f64, f64)> {
    items
        .iter()
        .filter(|item| is_meter_digit(item))
        .map(|item| match item {
            DrawItem::Glyph { origin, .. } => (origin.x, origin.y),
            _ => unreachable!(),
        })
        .collect()
}

#[test]
fn staff_strings_and_barlines_come_first() {
    let bars = vec![
        bar(vec![beat(1, chord(&[(1, Fret::Number(0))]))]),
        bar(vec![beat(1, chord(&[(2, Fret::Number(3))]))]),
    ];
    let left = 4.0;
    let items = emit(&bars, left);

    let lines: Vec<&DrawItem> = items
        .iter()
        .take_while(|item| matches!(item, DrawItem::Line { .. }))
        .collect();
    assert_eq!(lines.len(), 5 + 6 + 1 + 2 * 2);

    for line in 0..5u8 {
        let DrawItem::Line {
            from,
            to,
            role,
            thickness,
            address,
        } = lines[usize::from(line)]
        else {
            panic!("expected a staff line");
        };
        assert_eq!(*role, LineRole::Staff);
        assert_eq!(*thickness, bravura::STAFF_LINE_THICKNESS);
        assert_eq!(from.x, left);
        assert_eq!(from.y, T + f64::from(line));
        assert_eq!(to.x, left + 33.35);
        assert_eq!(to.y, T + f64::from(line));
        assert_eq!(*address, None);
    }
    assert_eq!(T, 5.75);
    assert_eq!(STAFF_BOTTOM, 9.75);

    for string in 1..=6u8 {
        let DrawItem::Line {
            from,
            to,
            role,
            thickness,
            address,
        } = lines[5 + usize::from(string - 1)]
        else {
            panic!("expected a string line");
        };
        assert_eq!(*role, LineRole::String);
        let y = string_y(string);
        assert_eq!(from.x, left);
        assert_eq!(from.y, y);
        assert_eq!(to.x, left + 33.35);
        assert_eq!(to.y, y);
        assert_eq!(*thickness, STRING_THICKNESS);
        assert_eq!(*address, None);
    }
    assert_eq!(string_y(1), TOP);
    assert_eq!(string_y(6), BOTTOM);
    assert_eq!(TOP, 17.25);
    assert_eq!(BOTTOM, 24.125);

    let opening = lines[11];
    assert_eq!(
        opening,
        &DrawItem::Line {
            from: Point { x: left, y: T },
            to: Point { x: left, y: BOTTOM },
            role: LineRole::Barline,
            thickness: BAR_THICKNESS,
            address: Some(addr(0, 0, None)),
        }
    );

    let closing = &lines[12..];
    assert_eq!(closing.len(), 4);
    // Each closing barline has a staff segment above its tab segment.
    for pair in closing.chunks(2) {
        let DrawItem::Line {
            from: staff_from,
            to: staff_to,
            role: staff_role,
            thickness: staff_thickness,
            address: staff_address,
        } = pair[0]
        else {
            panic!("expected a staff barline");
        };
        let DrawItem::Line {
            from: tab_from,
            to: tab_to,
            role: tab_role,
            thickness: tab_thickness,
            address: tab_address,
        } = pair[1]
        else {
            panic!("expected a tab barline");
        };
        assert_eq!(*staff_role, LineRole::Barline);
        assert_eq!(*tab_role, LineRole::Barline);
        assert_eq!(*staff_thickness, BAR_THICKNESS);
        assert_eq!(*tab_thickness, BAR_THICKNESS);
        assert_eq!(staff_from.y, T);
        assert_eq!(staff_to.y, STAFF_BOTTOM);
        assert_eq!(tab_from.y, TOP);
        assert_eq!(tab_to.y, BOTTOM);
        assert_eq!(staff_from.x, tab_from.x);
        assert_eq!(staff_address, tab_address);
    }
    let first_natural = reserve() + 2.75 + LEAD + 8.8;
    assert!((from(closing[0]).x - (left + first_natural)).abs() < 1e-9);
    assert_eq!(from(closing[2]).x, left + 33.35);
    assert_eq!(
        *closing[2],
        DrawItem::Line {
            from: Point {
                x: left + 33.35,
                y: T
            },
            to: Point {
                x: left + 33.35,
                y: STAFF_BOTTOM
            },
            role: LineRole::Barline,
            thickness: BAR_THICKNESS,
            address: Some(addr(1, 0, None)),
        }
    );
}

#[test]
fn clefs_key_and_meter_are_the_notation_prefix() {
    let bars = vec![bar(vec![beat(1, chord(&[(1, Fret::Number(0))]))])];
    let left = 4.0;
    let items = emit(&bars, left);
    let glyphs: Vec<&DrawItem> = items
        .iter()
        .filter(|item| matches!(item, DrawItem::Glyph { .. }))
        .collect();
    assert_eq!(glyphs.len(), 6);

    assert_eq!(
        glyphs[0],
        &DrawItem::Glyph {
            origin: Point {
                x: left + 1.125,
                y: T + 3.0,
            },
            codepoint: '\u{E052}',
            em: 4.0,
            address: None,
        }
    );
    assert_eq!(
        glyphs[1],
        &DrawItem::Glyph {
            origin: Point {
                x: left + 4.75,
                y: T
            },
            codepoint: '\u{E262}',
            em: 4.0,
            address: None,
        }
    );
    assert_eq!(
        glyphs[2],
        &DrawItem::Glyph {
            origin: Point {
                x: left + 2.5 - 0.810,
                y: (TOP + BOTTOM) / 2.0,
            },
            codepoint: '\u{E06D}',
            em: 4.0,
            address: None,
        }
    );
    for (index, y) in [(3, T + 1.0), (4, T + 3.0)] {
        assert_eq!(
            glyphs[index],
            &DrawItem::Glyph {
                origin: Point {
                    x: left + reserve() - 1.25,
                    y,
                },
                codepoint: '\u{E084}',
                em: 4.0,
                address: Some(addr(0, 0, None)),
            }
        );
    }
    // Beat glyphs follow the meter; this bar holds one whole note.
    match glyphs[5] {
        DrawItem::Glyph {
            codepoint, address, ..
        } => {
            assert_eq!(*codepoint, '\u{E0A2}');
            assert_eq!(*address, Some(addr(0, 0, Some(1))));
        }
        _ => panic!("expected a notehead"),
    }
}

#[test]
fn a_meter_is_printed_at_its_change_and_at_the_start_of_a_system() {
    let bars = vec![
        (
            TimeSignature::COMMON,
            bar(vec![beat(1, chord(&[(1, Fret::Number(0))]))]),
        ),
        (
            TimeSignature::COMMON,
            bar(vec![beat(1, chord(&[(1, Fret::Number(0))]))]),
        ),
        (
            meter(3, 4),
            bar(vec![beat(2, chord(&[(1, Fret::Number(0))]))]),
        ),
        (
            meter(3, 4),
            bar(vec![beat(2, chord(&[(1, Fret::Number(0))]))]),
        ),
        (
            meter(2, 4),
            bar(vec![beat(2, chord(&[(1, Fret::Number(0))]))]),
        ),
    ];
    let (meters, bars): (Vec<TimeSignature>, Vec<Bar>) = bars.into_iter().unzip();
    let masters = masters_with(meters);
    let left = 4.0;
    let items = emit_with(&masters, &bars, 0..bars.len(), left);
    let closing = closing_xs(&items);
    assert_eq!(closing.len(), 5);
    // The third bar's 3/4 starts half a space after the second barline.
    let change_x = closing[1] + 0.5;
    let last_x = closing[3] + 0.5;
    let prefix_x = left + reserve() - 1.25;
    // A shorter run is inset so both runs share the wider box: 3 in 3/4 and 2 in 2/4.
    let expected = [
        (prefix_x, T + 1.0),
        (prefix_x, T + 3.0),
        (change_x + 0.098, T + 1.0),
        (change_x, T + 3.0),
        (last_x + 0.048, T + 1.0),
        (last_x, T + 3.0),
    ];
    let digits = meter_digits(&items);
    assert_eq!(digits.len(), expected.len());
    for (actual, expected) in digits.into_iter().zip(expected) {
        assert!((actual.0 - expected.0).abs() < 1e-9, "{actual:?}");
        assert!((actual.1 - expected.1).abs() < 1e-9, "{actual:?}");
    }

    // A system that starts with the meter change prints it at the left prefix.
    let wrapped = emit_with(&masters, &bars, 2..5, left);
    let wrapped_closing = closing_xs(&wrapped);
    assert_eq!(wrapped_closing.len(), 3);
    let wrapped_last = wrapped_closing[1] + 0.5;
    let digits = meter_digits(&wrapped);
    let expected = [
        (prefix_x + 0.098, T + 1.0),
        (prefix_x, T + 3.0),
        (wrapped_last + 0.048, T + 1.0),
        (wrapped_last, T + 3.0),
    ];
    assert_eq!(digits.len(), expected.len());
    for (actual, expected) in digits.into_iter().zip(expected) {
        assert!((actual.0 - expected.0).abs() < 1e-9, "{actual:?}");
        assert!((actual.1 - expected.1).abs() < 1e-9, "{actual:?}");
    }
}

#[test]
fn twelve_eight_centres_the_shorter_denominator_run() {
    let bars = [bar(vec![beat(4, chord(&[(1, Fret::Number(0))]))])];
    let left = 4.0;
    let items = emit_with(&masters_with([meter(12, 8)]), &bars, 0..1, left);
    let box_x = left + reserve() - 1.25;
    assert!((prefix::meter_prefix(meter(12, 8)) - 3.99).abs() < 1e-9);
    let digits: Vec<(f64, f64, char)> = items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Glyph {
                origin, codepoint, ..
            } if ('\u{E080}'..='\u{E089}').contains(codepoint) => {
                Some((origin.x, origin.y, *codepoint))
            }
            _ => None,
        })
        .collect();
    let expected = [
        (box_x, T + 1.0, '\u{E081}'),
        (box_x + 1.336, T + 1.0, '\u{E082}'),
        (box_x + 0.688, T + 3.0, '\u{E088}'),
    ];
    assert_eq!(digits.len(), expected.len());
    for (actual, expected) in digits.iter().zip(expected) {
        assert!((actual.0 - expected.0).abs() < 1e-9);
        assert!((actual.1 - expected.1).abs() < 1e-9);
        assert_eq!(actual.2, expected.2);
    }
}

#[test]
fn chord_masks_centre_on_the_cursor_and_precede_ink() {
    let bars = vec![bar(vec![
        beat(4, chord(&[(3, Fret::Number(10)), (1, Fret::Number(5))])),
        beat(4, chord(&[(6, Fret::Muted)])),
        beat(2, BeatContent::Rest),
    ])];
    let left = 4.0;
    let items = emit(&bars, left);
    let x = left + reserve() + prefix::meter_prefix(TimeSignature::COMMON) + LEAD;

    let rects: Vec<(usize, &DrawItem)> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| matches!(item, DrawItem::Rect { .. }))
        .collect();
    assert_eq!(rects.len(), 3);
    let last_rect = rects[2].0;
    let first_ink = items
        .iter()
        .position(|item| matches!(item, DrawItem::Glyph { .. } | DrawItem::Text { .. }))
        .unwrap();
    assert!(last_rect < first_ink);

    let one = 0.8 + 0.9;
    let two = 0.8 + 0.9 * 2.0;
    let mut expected_rects = vec![
        (
            DrawItem::Rect {
                at: Point {
                    x: x - one / 2.0,
                    y: string_y(1) - MASK_HEIGHT / 2.0,
                },
                width: one,
                height: MASK_HEIGHT,
                address: Some(addr(0, 0, Some(1))),
            },
            "5",
            0.0,
        ),
        (
            DrawItem::Rect {
                at: Point {
                    x: x - two / 2.0,
                    y: string_y(3) - MASK_HEIGHT / 2.0,
                },
                width: two,
                height: MASK_HEIGHT,
                address: Some(addr(0, 0, Some(3))),
            },
            "10",
            0.0,
        ),
    ];
    let x2 = x + 5.6;
    expected_rects.push((
        DrawItem::Rect {
            at: Point {
                x: x2 - one / 2.0,
                y: string_y(6) - MASK_HEIGHT / 2.0,
            },
            width: one,
            height: MASK_HEIGHT,
            address: Some(addr(0, 1, Some(6))),
        },
        "x",
        5.6,
    ));
    for ((_, item), (expected_rect, token, dx)) in rects.iter().zip(&expected_rects) {
        assert_eq!(*item, expected_rect);
        let fret = items
            .iter()
            .find(|candidate| {
                matches!(
                    candidate,
                    DrawItem::Text {
                        role: TextRole::Fret,
                        value,
                        ..
                    } if value == token
                )
            })
            .unwrap();
        let DrawItem::Text {
            at,
            role,
            value,
            size,
            address,
        } = fret
        else {
            panic!("expected fret text");
        };
        assert_eq!(*role, TextRole::Fret);
        assert_eq!(value, token);
        assert_eq!(*size, FRET_SIZE);
        let DrawItem::Rect {
            address: rect_address,
            ..
        } = expected_rect
        else {
            panic!();
        };
        assert_eq!(address, rect_address);
        assert!((at.x - (x + dx)).abs() < 1e-9);
        let string = match *token {
            "5" => 1,
            "10" => 3,
            _ => 6,
        };
        assert!((at.y - (string_y(string) + BASELINE_DELTA)).abs() < 1e-9);
    }
}

#[test]
fn addresses_and_bar_numbers_follow_the_beats() {
    let bars = vec![
        bar(vec![
            beat(4, chord(&[(1, Fret::Number(5))])),
            beat(4, chord(&[(2, Fret::Number(7))])),
            beat(2, BeatContent::Rest),
        ]),
        bar(vec![beat(1, BeatContent::Rest)]),
        Bar { voices: Vec::new() },
    ];
    let left = 4.0;
    let items = emit(&bars, left);

    let barlines = barline_items(&items);
    // Opening plus two closing segments per bar.
    assert_eq!(barlines.len(), 7);
    assert_eq!(
        *barlines[0],
        DrawItem::Line {
            from: Point { x: left, y: T },
            to: Point { x: left, y: BOTTOM },
            role: LineRole::Barline,
            thickness: BAR_THICKNESS,
            address: Some(addr(0, 0, None)),
        }
    );
    // First bar's last beat is beat 2 (the rest); second bar's last beat is 0.
    match barlines[1] {
        DrawItem::Line { address, .. } => assert_eq!(*address, Some(addr(0, 2, None))),
        _ => panic!(),
    }
    match barlines[3] {
        DrawItem::Line { address, .. } => assert_eq!(*address, Some(addr(1, 0, None))),
        _ => panic!(),
    }
    // Empty bar has no beat, so no address.
    match barlines[5] {
        DrawItem::Line { from, address, .. } => {
            assert_eq!(*address, None);
            assert!(from.x > left);
        }
        _ => panic!(),
    }

    let texts: Vec<&DrawItem> = items
        .iter()
        .filter(|item| matches!(item, DrawItem::Text { .. }))
        .collect();
    let numbers: Vec<&DrawItem> = texts
        .iter()
        .copied()
        .filter(|item| {
            matches!(
                item,
                DrawItem::Text {
                    role: TextRole::BarNumber,
                    ..
                }
            )
        })
        .collect();
    assert_eq!(numbers.len(), 3);
    assert_eq!(
        *numbers[0],
        DrawItem::Text {
            at: Point {
                x: left + BAR_OFFSET,
                y: BAR_NUMBER_Y
            },
            role: TextRole::BarNumber,
            value: "1".to_string(),
            size: NUMBER_SIZE,
            address: Some(addr(0, 0, None)),
        }
    );
    assert_eq!(BAR_NUMBER_Y, 1.5);
    for (index, number) in numbers.iter().enumerate() {
        let DrawItem::Text {
            value,
            role,
            address,
            ..
        } = number
        else {
            panic!()
        };
        assert_eq!(*role, TextRole::BarNumber);
        assert_eq!(value, &(index + 1).to_string());
        if index == 2 {
            assert_eq!(*address, None);
        }
    }
    // Bar numbers come before fret text.
    let first_fret = texts
        .iter()
        .position(|item| {
            matches!(
                item,
                DrawItem::Text {
                    role: TextRole::Fret,
                    ..
                }
            )
        })
        .unwrap();
    let last_number = texts
        .iter()
        .rposition(|item| {
            matches!(
                item,
                DrawItem::Text {
                    role: TextRole::BarNumber,
                    ..
                }
            )
        })
        .unwrap();
    assert!(last_number < first_fret);

    // The empty bar contributes no masks.
    let mask_addresses: Vec<Option<Address>> = items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Rect { address, .. } => Some(*address),
            _ => None,
        })
        .collect();
    assert_eq!(
        mask_addresses,
        vec![Some(addr(0, 0, Some(1))), Some(addr(0, 1, Some(2))),]
    );
}

#[test]
fn notation_layers_paint_in_order_with_whole_beat_and_string_addresses() {
    let dotted_rest = Beat {
        duration: Duration {
            base: Fraction::new(1, 4),
            dots: 1,
            tuplets: Default::default(),
        },
        content: BeatContent::Rest,
        marks: Default::default(),
    };
    let dotted_low = Beat {
        duration: Duration {
            base: Fraction::new(1, 4),
            dots: 1,
            tuplets: Default::default(),
        },
        content: BeatContent::Notes {
            first: note(6, Fret::Number(0)),
            others: Vec::new(),
        },
        marks: Default::default(),
    };
    let sharp = beat(4, chord(&[(3, Fret::Number(8))]));
    let bars = vec![bar(vec![dotted_rest, dotted_low, sharp])];
    let items = emit(&bars, 4.0);

    let first_rect = items
        .iter()
        .position(|item| matches!(item, DrawItem::Rect { .. }))
        .unwrap();
    let first_clef = items
        .iter()
        .position(|item| matches!(item, DrawItem::Glyph { address: None, .. }))
        .unwrap();
    assert!(first_rect < first_clef);

    let ledgers: Vec<(usize, &DrawItem)> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| {
            matches!(
                item,
                DrawItem::Line {
                    role: LineRole::Ledger,
                    ..
                }
            )
        })
        .collect();
    assert_eq!(ledgers.len(), 3);
    for (offset, (index, item)) in ledgers.iter().enumerate() {
        let DrawItem::Line { address, from, .. } = item else {
            panic!("expected a ledger line");
        };
        assert!(*index < first_rect);
        assert_eq!(*address, Some(addr(0, 1, None)));
        assert!((from.y - (T + 5.0 + offset as f64)).abs() < 1e-9);
    }

    let glyph_pos = |codepoint: char, expected: Option<Address>| {
        items
            .iter()
            .position(|item| {
                matches!(
                    item,
                    DrawItem::Glyph {
                        codepoint: code,
                        address,
                        ..
                    } if *code == codepoint && *address == expected
                )
            })
            .unwrap_or_else(|| panic!("missing glyph {codepoint:?} at {expected:?}"))
    };
    let rest_glyph = glyph_pos('\u{E4E5}', Some(addr(0, 0, None)));
    let rest_dot = glyph_pos('\u{E1E7}', Some(addr(0, 0, None)));
    let low_head = glyph_pos('\u{E0A4}', Some(addr(0, 1, Some(6))));
    let low_dot = glyph_pos('\u{E1E7}', Some(addr(0, 1, Some(6))));
    let sharp_head = glyph_pos('\u{E0A4}', Some(addr(0, 2, Some(3))));
    let sharp_sign = glyph_pos('\u{E262}', Some(addr(0, 2, Some(3))));
    let meter = glyph_pos('\u{E084}', Some(addr(0, 0, None)));

    assert!(meter < rest_glyph);
    assert!(rest_glyph < rest_dot);
    assert!(rest_dot < low_head);
    assert!(low_head < low_dot);
    assert!(low_dot < sharp_head);
    assert!(sharp_head < sharp_sign);

    let last_number = items
        .iter()
        .rposition(|item| {
            matches!(
                item,
                DrawItem::Text {
                    role: TextRole::BarNumber,
                    ..
                }
            )
        })
        .unwrap();
    let first_fret = items
        .iter()
        .position(|item| {
            matches!(
                item,
                DrawItem::Text {
                    role: TextRole::Fret,
                    ..
                }
            )
        })
        .unwrap();
    assert!(sharp_sign < last_number);
    assert!(last_number < first_fret);
}

#[test]
fn silent_fill_has_no_rest_or_dot_glyphs() {
    let bars = vec![bar(vec![beat(4, chord(&[(1, Fret::Number(0))]))])];
    let items = emit(&bars, 4.0);
    let is_rest = |codepoint: char| ('\u{E4E3}'..='\u{E4EA}').contains(&codepoint);
    let rests = items
        .iter()
        .filter(|item| matches!(item, DrawItem::Glyph { codepoint, .. } if is_rest(*codepoint)))
        .count();
    assert_eq!(rests, 0);
    let dots = items
        .iter()
        .filter(|item| {
            matches!(
                item,
                DrawItem::Glyph {
                    codepoint: '\u{E1E7}',
                    ..
                }
            )
        })
        .count();
    assert_eq!(dots, 0);
    let heads = items
        .iter()
        .filter(|item| {
            matches!(
                item,
                DrawItem::Glyph {
                    codepoint: '\u{E0A4}',
                    ..
                }
            )
        })
        .count();
    assert_eq!(heads, 1);
    // The closing barline closes the only real beat, not the silent fill.
    let closing = barline_items(&items);
    match closing[1] {
        DrawItem::Line { address, .. } => assert_eq!(*address, Some(addr(0, 0, None))),
        _ => panic!(),
    }
}

#[test]
fn beams_and_stems_paint_after_ledgers_and_before_masks() {
    let low = chord(&[(6, Fret::Number(0))]);
    let bars = vec![bar(vec![beat(8, low.clone()), beat(8, low)])];
    let items = emit(&bars, 4.0);
    let position = |predicate: &dyn Fn(&DrawItem) -> bool| {
        items
            .iter()
            .position(predicate)
            .unwrap_or_else(|| panic!("missing item"))
    };
    let ledger_pos = position(&|item| {
        matches!(
            item,
            DrawItem::Line {
                role: LineRole::Ledger,
                ..
            }
        )
    });
    let beam_pos = position(&|item| matches!(item, DrawItem::Beam { .. }));
    let stem_pos = position(&|item| {
        matches!(
            item,
            DrawItem::Line {
                role: LineRole::Stem,
                ..
            }
        )
    });
    let rect_pos = position(&|item| matches!(item, DrawItem::Rect { .. }));
    let clef_pos = position(&|item| matches!(item, DrawItem::Glyph { address: None, .. }));
    assert!(ledger_pos < beam_pos);
    assert!(beam_pos < stem_pos);
    assert!(stem_pos < rect_pos);
    assert!(rect_pos < clef_pos);
    // The beam belongs to the first participating beat and carries a whole-beat address.
    let beam = items
        .iter()
        .find(|item| matches!(item, DrawItem::Beam { .. }))
        .unwrap();
    match beam {
        DrawItem::Beam { address, corners } => {
            assert_eq!(*address, Some(addr(0, 0, None)));
            assert!(corners[0].x < corners[1].x);
        }
        _ => panic!(),
    }
}
