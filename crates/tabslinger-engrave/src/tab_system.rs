//! Painting one tab system: lines, masks, clef, bar numbers and fret text.

use std::ops::Range;

use tabslinger_core::{Address, Bar, Beat, Note};

use crate::beat_spacing::{BarSpacing, LEAD, fret_token, mask_width};
use crate::draw_item::{DrawItem, LineRole, Point, TextRole};
use crate::system_breaks::CLEF_RESERVE;

/// Vertical distance between two strings.
pub(crate) const TAB_STEP: f64 = 1.375;
/// Top string line.
pub(crate) const TOP: f64 = 3.5;
/// Bottom string line.
pub(crate) const BOTTOM: f64 = TOP + 5.0 * TAB_STEP;
/// Height of a system without the gap below it.
pub(crate) const BODY: f64 = 12.0;
/// Thickness of a string line.
pub(crate) const STAFF_THICKNESS: f64 = 0.125;
/// Thickness of a barline.
pub(crate) const BAR_THICKNESS: f64 = 0.15;
/// Offset of a bar number from the bar's left edge.
pub(crate) const BAR_OFFSET: f64 = 0.375;
/// Height of the paper mask behind a fret token.
pub(crate) const MASK_HEIGHT: f64 = 1.5;
/// Size of the fret digits.
pub(crate) const FRET_SIZE: f64 = 1.5625;
/// Baseline offset below a string line for fret text.
pub(crate) const BASELINE_DELTA: f64 = 0.55;
/// Size of a bar number.
pub(crate) const NUMBER_SIZE: f64 = 1.4375;
/// Baseline height of a bar number.
const NUMBER_Y: f64 = 1.75;
/// Number of strings on the instrument.
const STRING_COUNT: u8 = 6;
/// Music-font code point of the tab clef.
const CLEF_CODEPOINT: char = '\u{E06D}';
/// Font size of the tab clef.
const CLEF_EM: f64 = 4.0;
/// Distance from the system's left edge to the clef pen x.
const CLEF_LEFT_PAD: f64 = 2.5;
/// Ink centre of the clef from its pen position.
const CLEF_INK_CENTER: f64 = 0.810;

/// The drawing list of one system, in paint order.
pub(crate) fn emit_system(
    bars: &[Bar],
    spacings: &[BarSpacing],
    range: Range<usize>,
    left: f64,
    width: f64,
    factor: f64,
) -> Vec<DrawItem> {
    let right = left + width;
    let mut items = Vec::new();

    // String lines, then the opening barline and each bar's closing barline.
    for string in 1..=STRING_COUNT {
        let y = string_y(string);
        items.push(DrawItem::Line {
            from: Point { x: left, y },
            to: Point { x: right, y },
            role: LineRole::String,
            thickness: STAFF_THICKNESS,
            address: None,
        });
    }
    let opening_address = beats(&bars[range.start])
        .first()
        .map(|_| address(range.start, 0, None));
    items.push(DrawItem::Line {
        from: Point { x: left, y: TOP },
        to: Point { x: left, y: BOTTOM },
        role: LineRole::Barline,
        thickness: BAR_THICKNESS,
        address: opening_address,
    });

    let mut barlines = Vec::new();
    let mut masks = Vec::new();
    let mut numbers = Vec::new();
    let mut frets = Vec::new();
    let mut cursor = left + CLEF_RESERVE;

    for bar_index in range.clone() {
        let bar = &bars[bar_index];
        let number_x = (if bar_index == range.start {
            left
        } else {
            cursor
        }) + BAR_OFFSET;
        let bar_beats = beats(bar);
        let first_beat = (!bar_beats.is_empty()).then(|| address(bar_index, 0, None));
        numbers.push(DrawItem::Text {
            at: Point {
                x: number_x,
                y: NUMBER_Y,
            },
            role: TextRole::BarNumber,
            value: (bar_index + 1).to_string(),
            size: NUMBER_SIZE,
            address: first_beat,
        });
        cursor += LEAD;
        for column in &spacings[bar_index].columns {
            if let Some(beat_index) = column.beat {
                let mut notes: Vec<Note> = bar_beats[beat_index].content.notes().collect();
                notes.sort_by_key(|note| note.string);
                for note in notes {
                    let x = cursor;
                    let y = string_y(note.string);
                    let note_address = Some(address(bar_index, beat_index, Some(note.string)));
                    let mask_w = mask_width(note.fret);
                    masks.push(DrawItem::Rect {
                        at: Point {
                            x: x - mask_w / 2.0,
                            y: y - MASK_HEIGHT / 2.0,
                        },
                        width: mask_w,
                        height: MASK_HEIGHT,
                        address: note_address,
                    });
                    frets.push(DrawItem::Text {
                        at: Point {
                            x,
                            y: y + BASELINE_DELTA,
                        },
                        role: TextRole::Fret,
                        value: fret_token(note.fret),
                        size: FRET_SIZE,
                        address: note_address,
                    });
                }
            }
            cursor += factor * column.step;
        }
        let last_beat = bar_beats
            .len()
            .checked_sub(1)
            .map(|beat| address(bar_index, beat, None));
        let end_x = if bar_index + 1 == range.end {
            right
        } else {
            cursor
        };
        barlines.push(DrawItem::Line {
            from: Point { x: end_x, y: TOP },
            to: Point {
                x: end_x,
                y: BOTTOM,
            },
            role: LineRole::Barline,
            thickness: BAR_THICKNESS,
            address: last_beat,
        });
    }

    items.extend(barlines);
    items.extend(masks);
    items.push(DrawItem::Glyph {
        origin: Point {
            x: left + CLEF_LEFT_PAD - CLEF_INK_CENTER,
            y: (TOP + BOTTOM) / 2.0,
        },
        codepoint: CLEF_CODEPOINT,
        em: CLEF_EM,
        address: None,
    });
    items.extend(numbers);
    items.extend(frets);
    items
}

fn beats(bar: &Bar) -> &[Beat] {
    bar.voices
        .first()
        .map_or(&[][..], |voice| voice.beats.as_slice())
}

fn string_y(string: u8) -> f64 {
    TOP + (string as f64 - 1.0) * TAB_STEP
}

fn address(bar: usize, beat: usize, string: Option<u8>) -> Address {
    Address {
        track: 0,
        bar,
        voice: 0,
        beat,
        string,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::beat_spacing::{LEAD, space_bar};
    use tabslinger_core::{BeatContent, Duration, Fret, Note, TimeSignature, Voice};

    fn note(string: u8, fret: Fret) -> Note {
        Note { string, fret }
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
        }
    }

    fn bar(beats: Vec<Beat>) -> Bar {
        Bar {
            meter: TimeSignature::COMMON,
            voices: vec![Voice { beats }],
        }
    }

    fn emit_natural(bars: &[Bar], left: f64) -> (Vec<DrawItem>, f64) {
        let spacings: Vec<BarSpacing> = bars.iter().map(space_bar).collect();
        let width = CLEF_RESERVE + spacings.iter().map(BarSpacing::natural).sum::<f64>();
        let items = emit_system(bars, &spacings, 0..bars.len(), left, width, 1.0);
        (items, width)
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

    #[test]
    fn strings_and_barlines_come_first() {
        let bars = vec![
            bar(vec![beat(1, chord(&[(1, Fret::Number(0))]))]),
            bar(vec![beat(1, chord(&[(2, Fret::Number(3))]))]),
        ];
        let left = 4.0;
        let (items, width) = emit_natural(&bars, left);

        let lines: Vec<&DrawItem> = items
            .iter()
            .take_while(|item| matches!(item, DrawItem::Line { .. }))
            .collect();
        assert_eq!(lines.len(), 6 + 1 + 2);

        for string in 1..=6u8 {
            let DrawItem::Line {
                from,
                to,
                role,
                thickness,
                address,
            } = lines[(string - 1) as usize]
            else {
                panic!("expected string line");
            };
            assert_eq!(*role, LineRole::String);
            let y = string_y(string);
            assert_eq!(from.x, left);
            assert_eq!(from.y, y);
            assert_eq!(to.x, left + width);
            assert_eq!(to.y, y);
            assert_eq!(*thickness, STAFF_THICKNESS);
            assert_eq!(*address, None);
        }
        assert_eq!(string_y(1), TOP);
        assert_eq!(string_y(6), BOTTOM);

        let opening = lines[6];
        assert_eq!(
            opening,
            &DrawItem::Line {
                from: Point { x: left, y: TOP },
                to: Point { x: left, y: BOTTOM },
                role: LineRole::Barline,
                thickness: BAR_THICKNESS,
                address: Some(addr(0, 0, None)),
            }
        );

        let closing: Vec<f64> = lines[7..]
            .iter()
            .map(|item| match item {
                DrawItem::Line {
                    from,
                    role: LineRole::Barline,
                    address,
                    ..
                } => {
                    assert_eq!(from.y, TOP);
                    let to = match item {
                        DrawItem::Line { to, .. } => to,
                        _ => unreachable!(),
                    };
                    assert_eq!(to.y, BOTTOM);
                    assert!(address.is_some());
                    from.x
                }
                _ => panic!("expected closing barline"),
            })
            .collect();
        let first_natural = CLEF_RESERVE + LEAD + 8.8;
        assert!((closing[0] - (left + first_natural)).abs() < 1e-9);
        assert_eq!(closing[1], left + width);
        assert_eq!(
            lines[8],
            &DrawItem::Line {
                from: Point {
                    x: left + width,
                    y: TOP
                },
                to: Point {
                    x: left + width,
                    y: BOTTOM
                },
                role: LineRole::Barline,
                thickness: BAR_THICKNESS,
                address: Some(addr(1, 0, None)),
            }
        );
    }

    #[test]
    fn one_clef_glyph_at_staff_centre() {
        let bars = vec![
            bar(vec![beat(1, chord(&[(1, Fret::Number(0))]))]),
            bar(vec![beat(1, chord(&[(2, Fret::Number(3))]))]),
        ];
        let left = 4.0;
        let (items, _) = emit_natural(&bars, left);
        let glyphs: Vec<&DrawItem> = items
            .iter()
            .filter(|item| matches!(item, DrawItem::Glyph { .. }))
            .collect();
        assert_eq!(glyphs.len(), 1);
        assert_eq!(
            glyphs[0],
            &DrawItem::Glyph {
                origin: Point {
                    x: left + CLEF_LEFT_PAD - CLEF_INK_CENTER,
                    y: (TOP + BOTTOM) / 2.0,
                },
                codepoint: '\u{E06D}',
                em: 4.0,
                address: None,
            }
        );
    }

    #[test]
    fn chord_masks_centre_on_the_cursor_and_precede_ink() {
        let bars = vec![bar(vec![
            beat(4, chord(&[(3, Fret::Number(10)), (1, Fret::Number(5))])),
            beat(4, chord(&[(6, Fret::Muted)])),
            beat(2, BeatContent::Rest),
        ])];
        let left = 4.0;
        let (items, _) = emit_natural(&bars, left);
        let x = left + CLEF_RESERVE + LEAD;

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
            Bar {
                meter: TimeSignature::COMMON,
                voices: vec![Voice { beats: Vec::new() }],
            },
        ];
        let left = 4.0;
        let (items, width) = emit_natural(&bars, left);

        let barlines: Vec<&DrawItem> = items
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
            .collect();
        // Opening plus one closing barline per bar.
        assert_eq!(barlines.len(), 4);
        assert_eq!(
            *barlines[0],
            DrawItem::Line {
                from: Point { x: left, y: TOP },
                to: Point { x: left, y: BOTTOM },
                role: LineRole::Barline,
                thickness: BAR_THICKNESS,
                address: Some(addr(0, 0, None)),
            }
        );
        // First bar's last beat is beat 2 (the rest); second bar's last beat is 0.
        match barlines[1] {
            DrawItem::Line { address, .. } => {
                assert_eq!(*address, Some(addr(0, 2, None)))
            }
            _ => panic!(),
        }
        match barlines[2] {
            DrawItem::Line { address, .. } => {
                assert_eq!(*address, Some(addr(1, 0, None)))
            }
            _ => panic!(),
        }
        // Empty bar has no beat, so no address.
        match barlines[3] {
            DrawItem::Line { from, address, .. } => {
                assert_eq!(*address, None);
                assert_eq!(from.x, left + width);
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
                    y: NUMBER_Y
                },
                role: TextRole::BarNumber,
                value: "1".to_string(),
                size: NUMBER_SIZE,
                address: Some(addr(0, 0, None)),
            }
        );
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
}
