//! Clef room, key signatures and time signatures, at a system's left edge and at a change.

use tabslinger_core::{Accidental, Address, Key, Letter, MasterBar, TimeSignature};

use crate::bravura;
use crate::draw_item::{DrawItem, Point};

/// Staff positions of the sharps, in F C G D A E B order.
const SHARP_STEPS: [f64; 7] = [0.0, 3.0, -1.0, 2.0, 5.0, 1.0, 4.0];
/// Staff positions of the flats, in B E A D G C F order.
const FLAT_STEPS: [f64; 7] = [4.0, 1.0, 5.0, 2.0, 6.0, 3.0, 7.0];
/// Distance from the system's left edge to the first key sign.
const KEY_START: f64 = 4.75;
/// Distance between two key signs.
const KEY_STEP: f64 = 1.25;
/// Room after a key change inside a system.
const KEY_GAP: f64 = 0.5;
/// Room after the widest meter digit run.
const METER_GAP: f64 = 0.87;

/// Letters in the order sharps and flats join a signature.
const SHARP_ORDER: [Letter; 7] = [
    Letter::F,
    Letter::C,
    Letter::G,
    Letter::D,
    Letter::A,
    Letter::E,
    Letter::B,
];
const FLAT_ORDER: [Letter; 7] = [
    Letter::B,
    Letter::E,
    Letter::A,
    Letter::D,
    Letter::G,
    Letter::C,
    Letter::F,
];

/// One sign of a key signature: its staff position and glyph.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct KeySign {
    step: f64,
    codepoint: char,
}

/// The signs that write `key` after `before`: naturals for the letters `key` no longer alters,
/// then `key`'s own sharps or flats.
pub(crate) fn key_signs(before: Key, key: Key) -> Vec<KeySign> {
    let mut signs: Vec<KeySign> = signature(before)
        .into_iter()
        .filter(|(letter, _)| key.alteration(*letter) == Accidental::Natural)
        .map(|(_, sign)| KeySign {
            codepoint: bravura::ACCIDENTAL_NATURAL.codepoint,
            ..sign
        })
        .collect();
    signs.extend(signature(key).into_iter().map(|(_, sign)| sign));
    signs
}

/// The sharps or flats of `key` with the letter each one alters.
fn signature(key: Key) -> Vec<(Letter, KeySign)> {
    let (order, steps, glyph) = if key.fifths() > 0 {
        (SHARP_ORDER, SHARP_STEPS, bravura::ACCIDENTAL_SHARP)
    } else {
        (FLAT_ORDER, FLAT_STEPS, bravura::ACCIDENTAL_FLAT)
    };
    order
        .into_iter()
        .zip(steps)
        .take(usize::from(key.fifths().unsigned_abs()))
        .map(|(letter, step)| {
            let sign = KeySign {
                step,
                codepoint: glyph.codepoint,
            };
            (letter, sign)
        })
        .collect()
}

/// The room a bar takes for its key: at the left edge of a system it starts, or in front of it
/// inside a system.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct KeyRoom {
    /// Width reserved before the first bar: clef, key signs and the room after them.
    pub(crate) opening: f64,
    /// Width of a key change drawn inside a system; zero without one.
    pub(crate) inline: f64,
}

pub(crate) fn key_room(before: Key, key: Key) -> KeyRoom {
    let count = key_signs(before, key).len() as f64;
    let changes = before.fifths() != key.fifths();
    KeyRoom {
        opening: 6.75 + KEY_STEP * count,
        inline: if changes {
            KEY_STEP * count + KEY_GAP
        } else {
            0.0
        },
    }
}

/// The key of the bar before `index`, or its own at the first bar.
pub(crate) fn key_before(bars: &[MasterBar], index: usize) -> Key {
    bars[index.saturating_sub(1)].key
}

/// The meter prefix of every bar: its width when the meter is printed, zero when unchanged.
pub(crate) fn bar_prefixes(bars: &[MasterBar]) -> Vec<f64> {
    let mut previous = None;
    bars.iter()
        .map(|bar| {
            let prefix = if previous == Some(bar.meter) {
                0.0
            } else {
                meter_prefix(bar.meter)
            };
            previous = Some(bar.meter);
            prefix
        })
        .collect()
}

/// Key signs at a system's left edge, after the clef.
pub(crate) fn opening_key(left: f64, top: f64, signs: &[KeySign]) -> Vec<DrawItem> {
    draw_signs(left + KEY_START, top, signs)
}

/// Key signs from pen position `x`.
pub(crate) fn draw_signs(x: f64, top: f64, signs: &[KeySign]) -> Vec<DrawItem> {
    signs
        .iter()
        .enumerate()
        .map(|(index, sign)| DrawItem::Glyph {
            origin: Point {
                x: x + KEY_STEP * index as f64,
                y: top + sign.step / 2.0,
            },
            codepoint: sign.codepoint,
            em: bravura::EM,
            address: None,
        })
        .collect()
}

/// Width of a printed meter: the wider digit run and the room after it.
pub(crate) fn meter_prefix(meter: TimeSignature) -> f64 {
    meter_width(meter) + METER_GAP
}

/// The two meter rows, each run centred in the wider one's box.
pub(crate) fn meter_digits(
    top: f64,
    box_x: f64,
    meter: TimeSignature,
    address: Option<Address>,
) -> Vec<DrawItem> {
    let box_width = meter_width(meter);
    let mut items = Vec::new();
    push_run(
        &mut items,
        digits(meter.numerator),
        box_x,
        top + 1.0,
        box_width,
        address,
    );
    push_run(
        &mut items,
        digits(meter.denominator),
        box_x,
        top + 3.0,
        box_width,
        address,
    );
    items
}

fn push_run(
    items: &mut Vec<DrawItem>,
    digits: Vec<u8>,
    box_x: f64,
    y: f64,
    box_width: f64,
    address: Option<Address>,
) {
    let run_width: f64 = digits.iter().copied().map(advance).sum();
    let mut x = box_x + (box_width - run_width) / 2.0;
    for digit in digits {
        items.push(DrawItem::Glyph {
            origin: Point { x, y },
            codepoint: bravura::time_signature_digit(digit),
            em: bravura::EM,
            address,
        });
        x += advance(digit);
    }
}

fn meter_width(meter: TimeSignature) -> f64 {
    run_width(meter.numerator).max(run_width(meter.denominator))
}

fn run_width(value: u8) -> f64 {
    digits(value).into_iter().map(advance).sum()
}

fn digits(value: u8) -> Vec<u8> {
    value.to_string().bytes().map(|byte| byte - b'0').collect()
}

fn advance(digit: u8) -> f64 {
    bravura::TIME_SIGNATURE_ADVANCES[usize::from(digit)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use tabslinger_core::{Mode, TimeSignature};

    fn bar(meter: TimeSignature) -> MasterBar {
        MasterBar {
            meter,
            key: Key::C_MAJOR,
            tempo_bpm: 96,
            section: None,
            repeat_start: false,
            repeat_end: None,
            ending: Default::default(),
        }
    }

    fn major(fifths: i8) -> Key {
        Key::new(fifths, Mode::Major).unwrap()
    }

    /// The signature of `key` with no change before it.
    fn key_signature(left: f64, top: f64, key: Key) -> Vec<DrawItem> {
        opening_key(left, top, &key_signs(key, key))
    }

    fn codepoints(before: i8, after: i8) -> Vec<(f64, char)> {
        key_signs(major(before), major(after))
            .iter()
            .map(|sign| (sign.step, sign.codepoint))
            .collect()
    }

    #[test]
    fn a_key_change_cancels_the_letters_the_new_key_leaves_natural() {
        let natural = bravura::ACCIDENTAL_NATURAL.codepoint;
        let sharp = bravura::ACCIDENTAL_SHARP.codepoint;
        let flat = bravura::ACCIDENTAL_FLAT.codepoint;
        assert_eq!(codepoints(2, 0), [(0.0, natural), (3.0, natural)]);
        assert_eq!(codepoints(2, 1), [(3.0, natural), (0.0, sharp)]);
        assert_eq!(codepoints(1, -1), [(0.0, natural), (4.0, flat)]);
        assert_eq!(codepoints(1, 2), [(0.0, sharp), (3.0, sharp)]);
    }

    #[test]
    fn only_a_changed_signature_takes_room_inside_a_system() {
        assert_close(key_room(major(1), major(1)).inline, 0.0);
        assert_close(key_room(major(1), major(-1)).inline, 3.0);
        assert_close(key_room(major(1), major(0)).opening, 8.0);
    }

    fn meter(numerator: u8, denominator: u8) -> TimeSignature {
        TimeSignature {
            numerator,
            denominator,
        }
    }

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn reserve_grows_by_one_key_sign() {
        for (fifths, expected) in [(0, 6.75), (1, 8.0), (7, 15.5), (-7, 15.5)] {
            assert_close(key_room(major(fifths), major(fifths)).opening, expected);
        }
    }

    #[test]
    fn a_meter_is_printed_only_when_it_changes() {
        let bars = vec![
            bar(TimeSignature::COMMON),
            bar(TimeSignature::COMMON),
            bar(meter(3, 4)),
            bar(meter(3, 4)),
            bar(meter(2, 4)),
        ];
        assert_eq!(bar_prefixes(&bars), vec![2.75, 0.0, 2.75, 0.0, 2.75]);
    }

    #[test]
    fn meter_width_follows_the_wider_digit_run() {
        assert_close(meter_prefix(TimeSignature::COMMON), 2.75);
        assert_close(meter_prefix(meter(12, 8)), 3.99);
        assert_close(meter_prefix(meter(7, 8)), 2.634);
    }

    #[test]
    fn meter_rows_centre_each_run_in_the_wider_box() {
        let address = Address {
            track: 0,
            bar: 0,
            voice: 0,
            beat: 0,
            string: None,
        };
        let items = meter_digits(5.75, 10.0, meter(12, 8), Some(address));
        let expected = [(10.0, 6.75), (11.336, 6.75), (10.688, 8.75)];
        assert_eq!(items.len(), expected.len());
        for (item, (x, y)) in items.iter().zip(expected) {
            let DrawItem::Glyph {
                origin,
                codepoint,
                em,
                address: item_address,
            } = item
            else {
                panic!("expected a meter digit");
            };
            assert_close(origin.x, x);
            assert_close(origin.y, y);
            assert_eq!(*em, bravura::EM);
            assert_eq!(*item_address, Some(address));
            assert!(('\u{E080}'..='\u{E089}').contains(codepoint));
        }
    }

    #[test]
    fn sharp_signs_follow_the_order_of_fifths() {
        let key = Key::new(3, Mode::Major).unwrap();
        let items = key_signature(4.0, 5.75, key);
        assert_eq!(items.len(), 3);
        let expected = [(8.75, 5.75), (10.0, 7.25), (11.25, 5.25)];
        for (item, (x, y)) in items.iter().zip(expected) {
            let DrawItem::Glyph {
                origin, codepoint, ..
            } = item
            else {
                panic!("expected a key sign");
            };
            assert_close(origin.x, x);
            assert_close(origin.y, y);
            assert_eq!(*codepoint, bravura::ACCIDENTAL_SHARP.codepoint);
        }
    }

    #[test]
    fn flat_signs_and_natural_keys_are_drawn_or_empty() {
        let flats = key_signature(4.0, 5.75, Key::new(-2, Mode::Major).unwrap());
        assert_eq!(flats.len(), 2);
        assert_eq!(
            flats[0],
            DrawItem::Glyph {
                origin: Point { x: 8.75, y: 7.75 },
                codepoint: bravura::ACCIDENTAL_FLAT.codepoint,
                em: bravura::EM,
                address: None,
            }
        );
        assert_eq!(
            flats[1],
            DrawItem::Glyph {
                origin: Point { x: 10.0, y: 6.25 },
                codepoint: bravura::ACCIDENTAL_FLAT.codepoint,
                em: bravura::EM,
                address: None,
            }
        );
        assert!(key_signature(4.0, 5.75, Key::new(0, Mode::Major).unwrap()).is_empty());
    }
}
