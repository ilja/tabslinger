//! Placing noteheads, ledgers, accidentals and dots relative to a column.

use std::collections::BTreeMap;

use tabslinger_core::Accidental;

use crate::beams::Direction;
use crate::bravura::{self, Glyph, Notehead};
use crate::metrics::T;
use crate::notation::{AccidentalLayout, DotLayout, LedgerLayout};

/// Horizontal gap between a head and its accidental, or ledger extension and accidental.
const ACCIDENTAL_GAP: f64 = 0.30;
/// Gap after a lone natural sign.
const LONE_NATURAL_GAP: f64 = 0.326;
/// Clearance left of an extended ledger line.
const LEDGER_CLEARANCE: f64 = 0.15;
/// Vertical room between two accidentals in the same column.
const ACCIDENTAL_MIN_DISTANCE: f64 = 3.5;
/// Horizontal gap between two accidental columns.
const ACCIDENTAL_COLUMN_GAP: f64 = 0.15;
/// Gap after the rightmost head ink before the first dot.
pub(crate) const DOT_GAP: f64 = 0.30;
/// Distance between two successive dots.
pub(crate) const DOT_STEP: f64 = 0.70;
/// Ink width of one augmentation dot.
pub(crate) const DOT_WIDTH: f64 = bravura::AUGMENTATION_DOT.ink_width;
/// Vertical distance between two conflicting dot rows.
const DOT_ROW_STEP: f64 = 1.0;
/// Baseline of rest dots.
pub(crate) const REST_DOT_Y: f64 = T + 1.5;

#[derive(Clone)]
pub(crate) struct RawHead {
    pub(crate) string: u8,
    pub(crate) step: i16,
    pub(crate) glyph: Notehead,
    pub(crate) printed: Option<Accidental>,
    pub(crate) alteration: Option<Accidental>,
}

#[derive(Clone)]
pub(crate) struct PlacedHead {
    pub(crate) raw: RawHead,
    pub(crate) glyph: Notehead,
    pub(crate) pen_x: f64,
    pub(crate) y: f64,
    pub(crate) displaced: bool,
}

struct Place {
    heads: Vec<usize>,
    step: i16,
    alteration: Option<Accidental>,
    width: f64,
    offset: Option<f64>,
    displaced: bool,
}

pub(crate) fn place_heads(heads: &[RawHead], direction: Direction, whole: bool) -> Vec<PlacedHead> {
    let mut places: Vec<Place> = Vec::new();
    for (index, head) in heads.iter().enumerate() {
        let found = places
            .iter_mut()
            .find(|place| place.step == head.step && place.alteration == head.alteration);
        if let Some(place) = found {
            place.heads.push(index);
        } else {
            places.push(Place {
                heads: vec![index],
                step: head.step,
                alteration: head.alteration,
                width: head.glyph.glyph.ink_width,
                offset: None,
                displaced: false,
            });
        }
    }
    let order: Vec<usize> = match direction {
        Direction::Up => (0..places.len()).rev().collect(),
        Direction::Down => (0..places.len()).collect(),
    };
    let mut previous: Option<(i16, bool, f64)> = None;
    for &index in &order {
        let (step, width) = (places[index].step, places[index].width);
        let (displaced, offset) = match previous {
            Some((prev_step, prev_displaced, prev_width))
                if step == prev_step || (step - prev_step).abs() == 1 =>
            {
                if prev_displaced {
                    (false, 0.0)
                } else {
                    let clearance = if whole { 0.0 } else { bravura::STEM_THICKNESS };
                    let magnitude = (width + prev_width) / 2.0 - clearance;
                    let sign = match direction {
                        Direction::Up => 1.0,
                        Direction::Down => -1.0,
                    };
                    (true, sign * magnitude)
                }
            }
            _ => (false, 0.0),
        };
        places[index].offset = Some(offset);
        places[index].displaced = displaced;
        previous = Some((step, displaced, width));
    }
    let mut placed = vec![
        PlacedHead {
            raw: RawHead {
                string: 0,
                step: 0,
                glyph: bravura::NOTEHEAD_BLACK,
                printed: None,
                alteration: None,
            },
            glyph: bravura::NOTEHEAD_BLACK,
            pen_x: 0.0,
            y: 0.0,
            displaced: false,
        };
        heads.len()
    ];
    for place in &places {
        for &head_index in &place.heads {
            let head = &heads[head_index];
            let width = head.glyph.glyph.ink_width;
            let pen_x = -width / 2.0 + place.offset.unwrap_or(0.0);
            placed[head_index] = PlacedHead {
                raw: head.clone(),
                glyph: head.glyph,
                pen_x,
                y: T + f64::from(head.step) / 2.0,
                displaced: place.displaced,
            };
        }
    }
    placed
}

pub(crate) fn ledger_levels(step: i16) -> Vec<i16> {
    let mut levels = Vec::new();
    if step <= -2 {
        let mut level = -2;
        while level >= step {
            levels.push(level);
            level -= 2;
        }
    } else if step >= 10 {
        let mut level = 10;
        while level <= step {
            levels.push(level);
            level += 2;
        }
    }
    levels
}

pub(crate) fn layout_ledgers(heads: &[PlacedHead]) -> BTreeMap<i16, LedgerLayout> {
    let mut bounds: BTreeMap<i16, (f64, f64)> = BTreeMap::new();
    for head in heads {
        let width = head.glyph.glyph.ink_width;
        for level in ledger_levels(head.raw.step) {
            let entry = bounds
                .entry(level)
                .or_insert((f64::INFINITY, f64::NEG_INFINITY));
            entry.0 = entry.0.min(head.pen_x);
            entry.1 = entry.1.max(head.pen_x + width);
        }
    }
    bounds
        .into_iter()
        .map(|(level, (left, right))| {
            (
                level,
                LedgerLayout {
                    left: left - bravura::LEGER_LINE_EXTENSION,
                    right: right + bravura::LEGER_LINE_EXTENSION,
                    y: T + f64::from(level) / 2.0,
                },
            )
        })
        .collect()
}

struct Sign {
    head_index: usize,
    glyph: Glyph,
    y: f64,
    base_right: f64,
}

struct AccidentalColumn {
    signs: Vec<usize>,
    width: f64,
}

pub(crate) fn layout_accidentals(
    heads: &[PlacedHead],
    ledgers: &BTreeMap<i16, LedgerLayout>,
) -> Vec<Option<AccidentalLayout>> {
    let leftmost = heads
        .iter()
        .map(|head| head.pen_x)
        .fold(f64::INFINITY, f64::min);
    let entries: Vec<(usize, Accidental)> = heads
        .iter()
        .enumerate()
        .filter_map(|(index, head)| head.raw.printed.map(|sign| (index, sign)))
        .collect();
    let lone_natural = entries.len() == 1 && entries[0].1 == Accidental::Natural;
    let mut signs = Vec::with_capacity(entries.len());
    for &(head_index, alteration) in &entries {
        let head = &heads[head_index];
        let gap = if lone_natural {
            LONE_NATURAL_GAP
        } else {
            ACCIDENTAL_GAP
        };
        let levels = ledger_levels(head.raw.step);
        let ledger_left = levels
            .iter()
            .filter_map(|level| ledgers.get(level).map(|ledger| ledger.left))
            .fold(f64::INFINITY, f64::min);
        let base_right = if ledger_left.is_finite() {
            (leftmost - gap).min(ledger_left - LEDGER_CLEARANCE)
        } else {
            leftmost - gap
        };
        signs.push(Sign {
            head_index,
            glyph: accidental_glyph(alteration),
            y: head.y,
            base_right,
        });
    }
    let mut columns: Vec<AccidentalColumn> = Vec::new();
    for (index, sign) in signs.iter().enumerate() {
        let mut placed = false;
        for column in &mut columns {
            let clear = column
                .signs
                .iter()
                .all(|&other| (signs[other].y - sign.y).abs() >= ACCIDENTAL_MIN_DISTANCE - 1e-9);
            if clear {
                column.signs.push(index);
                column.width = column.width.max(sign.glyph.ink_width);
                placed = true;
                break;
            }
        }
        if !placed {
            columns.push(AccidentalColumn {
                signs: vec![index],
                width: sign.glyph.ink_width,
            });
        }
    }
    let mut out = vec![None; heads.len()];
    let mut previous_left: Option<f64> = None;
    for column in &columns {
        match previous_left {
            Some(left) => {
                let right = left - ACCIDENTAL_COLUMN_GAP;
                for &index in &column.signs {
                    let sign = &signs[index];
                    out[sign.head_index] = Some(AccidentalLayout {
                        glyph: sign.glyph,
                        pen_x: right - sign.glyph.ink_width,
                        y: sign.y,
                    });
                }
                previous_left = Some(right - column.width);
            }
            None => {
                let mut left = f64::INFINITY;
                for &index in &column.signs {
                    let sign = &signs[index];
                    out[sign.head_index] = Some(AccidentalLayout {
                        glyph: sign.glyph,
                        pen_x: sign.base_right - sign.glyph.ink_width,
                        y: sign.y,
                    });
                    left = left.min(sign.base_right - sign.glyph.ink_width);
                }
                previous_left = Some(left);
            }
        }
    }
    out
}

/// A head that may carry dots, and whether its voice writes them below a line.
pub(crate) struct DotHead<'a> {
    pub(crate) head: &'a PlacedHead,
    pub(crate) dots: u8,
    pub(crate) below: bool,
}

/// The dots of the heads of one column, all in one set of columns right of the outermost
/// head or `extra_right`. A dot on a line moves to the space above, or below for a voice
/// that writes down; a taken space sends it further down.
pub(crate) fn layout_voice_dots(
    heads: &[DotHead<'_>],
    extra_right: Option<f64>,
) -> Vec<Vec<DotLayout>> {
    let mut out = vec![Vec::new(); heads.len()];
    if heads.iter().all(|entry| entry.dots == 0) {
        return out;
    }
    let rightmost = heads
        .iter()
        .map(|entry| entry.head.pen_x + entry.head.glyph.glyph.ink_width)
        .chain(extra_right)
        .fold(f64::NEG_INFINITY, f64::max);
    let mut rows: Vec<f64> = Vec::new();
    let mut assigned: Vec<Option<f64>> = vec![None; heads.len()];
    for (index, entry) in heads.iter().enumerate() {
        if entry.dots == 0 {
            continue;
        }
        let head = entry.head;
        let shared = (0..index).find(|&other| {
            let before = heads[other].head;
            before.raw.step == head.raw.step && (before.pen_x - head.pen_x).abs() < 1e-9
        });
        let row = match shared.and_then(|other| assigned[other]) {
            Some(row) => row,
            None => {
                let on_line = head.raw.step.rem_euclid(2) == 0;
                let mut row = match (on_line, entry.below) {
                    (false, _) => head.y,
                    (true, false) => head.y - 0.5,
                    (true, true) => head.y + 0.5,
                };
                while rows
                    .iter()
                    .any(|&occupied| (occupied - row).abs() < DOT_ROW_STEP - 1e-9)
                {
                    row += DOT_ROW_STEP;
                }
                rows.push(row);
                row
            }
        };
        assigned[index] = Some(row);
        out[index] = dot_columns(rightmost + DOT_GAP, entry.dots)
            .into_iter()
            .map(|pen_x| DotLayout { pen_x, y: row })
            .collect();
    }
    out
}

fn dot_columns(first: f64, dots: u8) -> Vec<f64> {
    (0..usize::from(dots))
        .map(|index| first + DOT_STEP * index as f64)
        .collect()
}

/// Dot columns of a rest, placed just beyond its right ink edge at rest height.
pub(crate) fn rest_dots(ink_right: f64, dots: u8) -> Vec<DotLayout> {
    dot_columns(ink_right + DOT_GAP, dots)
        .into_iter()
        .map(|pen_x| DotLayout {
            pen_x,
            y: REST_DOT_Y,
        })
        .collect()
}

pub(crate) fn accidental_glyph(alteration: Accidental) -> Glyph {
    match alteration {
        Accidental::DoubleFlat => bravura::ACCIDENTAL_DOUBLE_FLAT,
        Accidental::Flat => bravura::ACCIDENTAL_FLAT,
        Accidental::Natural => bravura::ACCIDENTAL_NATURAL,
        Accidental::Sharp => bravura::ACCIDENTAL_SHARP,
        Accidental::DoubleSharp => bravura::ACCIDENTAL_DOUBLE_SHARP,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bravura;

    fn layout_head_dots(
        heads: &[PlacedHead],
        dots: u8,
        extra_right: Option<f64>,
    ) -> Vec<Vec<DotLayout>> {
        let entries: Vec<DotHead<'_>> = heads
            .iter()
            .map(|head| DotHead {
                head,
                dots,
                below: false,
            })
            .collect();
        layout_voice_dots(&entries, extra_right)
    }

    fn raw(
        step: i16,
        string: u8,
        printed: Option<Accidental>,
        alteration: Option<Accidental>,
    ) -> RawHead {
        RawHead {
            string,
            step,
            glyph: bravura::NOTEHEAD_BLACK,
            printed,
            alteration,
        }
    }

    fn sorted(mut heads: Vec<RawHead>) -> Vec<RawHead> {
        heads.sort_by_key(|head| (head.step, head.string));
        heads
    }

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn seconds_displace_alternately_and_reset_after_a_gap() {
        let heads = sorted(vec![
            raw(4, 1, None, None),
            raw(5, 2, None, None),
            raw(6, 3, None, None),
        ]);
        let placed = place_heads(&heads, Direction::Up, false);
        // Traversal was bottom-up: step 6 normal, step 5 displaced right, step 4 normal.
        let by_step = |step: i16| {
            placed
                .iter()
                .find(|head| head.raw.step == step)
                .unwrap()
                .pen_x
        };
        assert_close(by_step(6), -0.59);
        assert_close(by_step(5), -0.59 + 1.06);
        assert_close(by_step(4), -0.59);

        let down_heads = sorted(vec![
            raw(4, 1, None, None),
            raw(5, 2, None, None),
            raw(6, 3, None, None),
        ]);
        let down = place_heads(&down_heads, Direction::Down, false);
        let by_step = |step: i16| {
            down.iter()
                .find(|head| head.raw.step == step)
                .unwrap()
                .pen_x
        };
        assert_close(by_step(4), -0.59);
        assert_close(by_step(5), -0.59 - 1.06);
        assert_close(by_step(6), -0.59);

        let gapped = place_heads(
            &sorted(vec![raw(4, 1, None, None), raw(6, 2, None, None)]),
            Direction::Up,
            false,
        );
        assert_close(gapped[0].pen_x, -0.59);
        assert_close(gapped[1].pen_x, -0.59);
    }

    #[test]
    fn whole_seconds_omit_the_stem_thickness() {
        let mut heads = sorted(vec![raw(4, 1, None, None), raw(5, 2, None, None)]);
        for head in &mut heads {
            head.glyph = bravura::NOTEHEAD_WHOLE;
        }
        let placed = place_heads(&heads, Direction::Up, true);
        // Bottom-up: the lower head (step 5) stays normal; the upper head moves right.
        assert_close(placed[0].pen_x, -0.844 + 1.688);
        assert_close(placed[1].pen_x, -0.844);
    }

    #[test]
    fn unisons_share_geometry_and_different_alterations_take_opposite_sides() {
        let same = place_heads(
            &sorted(vec![
                raw(4, 1, None, Some(Accidental::Natural)),
                raw(4, 2, None, Some(Accidental::Natural)),
            ]),
            Direction::Up,
            false,
        );
        assert_close(same[0].pen_x, same[1].pen_x);
        assert_eq!(same[0].raw.string, 1);
        assert_eq!(same[1].raw.string, 2);

        let different = place_heads(
            &sorted(vec![
                raw(4, 1, Some(Accidental::Natural), Some(Accidental::Natural)),
                raw(4, 2, Some(Accidental::Sharp), Some(Accidental::Sharp)),
            ]),
            Direction::Up,
            false,
        );
        assert!((different[0].pen_x - different[1].pen_x).abs() > 1.0);
        assert!(
            different
                .iter()
                .any(|head| (head.pen_x + 0.59).abs() < 1e-9)
        );
    }

    #[test]
    fn accidentals_pack_into_columns_and_clear_ledgers() {
        let heads = sorted(vec![
            raw(0, 1, Some(Accidental::Sharp), Some(Accidental::Sharp)),
            raw(2, 2, Some(Accidental::Flat), Some(Accidental::Flat)),
            raw(4, 3, Some(Accidental::Natural), Some(Accidental::Natural)),
        ]);
        let placed = place_heads(&heads, Direction::Up, false);
        let ledgers = layout_ledgers(&placed);
        let accidentals = layout_accidentals(&placed, &ledgers);
        assert_close(accidentals[0].unwrap().pen_x, -1.886);
        assert_close(accidentals[1].unwrap().pen_x, -2.94);
        assert_close(accidentals[2].unwrap().pen_x, -3.762);

        // Signs at least 3.5 spaces apart share a column.
        let far = sorted(vec![
            raw(0, 1, Some(Accidental::Sharp), Some(Accidental::Sharp)),
            raw(8, 2, Some(Accidental::Sharp), Some(Accidental::Sharp)),
        ]);
        let placed = place_heads(&far, Direction::Up, false);
        let ledgers = layout_ledgers(&placed);
        let accidentals = layout_accidentals(&placed, &ledgers);
        assert_close(accidentals[0].unwrap().pen_x, -1.886);
        assert_close(accidentals[1].unwrap().pen_x, -1.886);

        // A lone natural uses its slightly wider gap.
        let lone = sorted(vec![raw(
            4,
            1,
            Some(Accidental::Natural),
            Some(Accidental::Natural),
        )]);
        let placed = place_heads(&lone, Direction::Up, false);
        let ledgers = layout_ledgers(&placed);
        let accidentals = layout_accidentals(&placed, &ledgers);
        assert_close(accidentals[0].unwrap().pen_x, -1.588);

        // A ledger extension pushes its accidental further left to clear it by .15.
        let ledger_note = sorted(vec![raw(
            -2,
            1,
            Some(Accidental::Sharp),
            Some(Accidental::Sharp),
        )]);
        let placed = place_heads(&ledger_note, Direction::Up, false);
        let ledgers = layout_ledgers(&placed);
        let accidentals = layout_accidentals(&placed, &ledgers);
        assert_close(accidentals[0].unwrap().pen_x, -2.136);
    }

    #[test]
    fn a_displaced_ledger_head_keeps_its_accidental_clear_of_normal_heads() {
        // E♭ major needs a printed natural on A5. Up stem displaces A5 above G5 onto the right.
        let heads = sorted(vec![
            raw(-2, 1, Some(Accidental::Natural), Some(Accidental::Natural)),
            raw(-1, 2, None, Some(Accidental::Natural)),
            raw(14, 3, None, Some(Accidental::Natural)),
        ]);
        let placed = place_heads(&heads, Direction::Up, false);
        let ledgers = layout_ledgers(&placed);
        let accidentals = layout_accidentals(&placed, &ledgers);
        let sign = accidentals[0].unwrap();
        let right = sign.pen_x + sign.glyph.ink_width;
        // Clear both the leftmost normal head (-0.59) by the lone-natural gap and the ledger.
        assert_close(right, -0.59 - LONE_NATURAL_GAP);
    }

    #[test]
    fn the_first_accidental_column_aligns_each_sign_to_its_own_clearance() {
        // Above-staff ledger sign and a normal sign far below share one column.
        let heads = sorted(vec![
            raw(-2, 1, Some(Accidental::Sharp), Some(Accidental::Sharp)),
            raw(8, 2, Some(Accidental::Flat), Some(Accidental::Flat)),
        ]);
        let placed = place_heads(&heads, Direction::Down, false);
        let ledgers = layout_ledgers(&placed);
        let accidentals = layout_accidentals(&placed, &ledgers);
        let ledger_sign = accidentals[0].unwrap();
        let normal_sign = accidentals[1].unwrap();
        assert_close(
            ledger_sign.pen_x + ledger_sign.glyph.ink_width,
            -0.99 - LEDGER_CLEARANCE,
        );
        assert_close(
            normal_sign.pen_x + normal_sign.glyph.ink_width,
            -0.59 - ACCIDENTAL_GAP,
        );
    }

    #[test]
    fn dots_step_across_and_pack_conflicting_rows() {
        let heads = sorted(vec![
            raw(1, 1, None, Some(Accidental::Natural)),
            raw(2, 2, None, Some(Accidental::Natural)),
        ]);
        let placed = place_heads(&heads, Direction::Up, false);
        let dots = layout_head_dots(&placed, 2, None);
        let rightmost = placed
            .iter()
            .map(|head| head.pen_x + head.glyph.glyph.ink_width)
            .fold(f64::NEG_INFINITY, f64::max);
        assert_close(rightmost, 1.65);
        assert_eq!(dots[0].len(), 2);
        assert_eq!(dots[1].len(), 2);
        assert_close(dots[0][0].pen_x, 1.95);
        assert_close(dots[0][1].pen_x, 2.65);
        assert_close(dots[1][0].pen_x, 1.95);
        // Both heads sit on the same dot baseline; the lower one shifts down one space.
        assert_close(dots[0][0].y, T + 0.5);
        assert_close(dots[1][0].y, T + 1.5);

        let unison = place_heads(
            &sorted(vec![
                raw(1, 1, None, Some(Accidental::Natural)),
                raw(1, 2, None, Some(Accidental::Natural)),
            ]),
            Direction::Up,
            false,
        );
        let dots = layout_head_dots(&unison, 1, None);
        assert_close(dots[0][0].y, dots[1][0].y);
    }
}
