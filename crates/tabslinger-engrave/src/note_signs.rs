//! The signs that stand by a note on the staff: staccato and accents, ghost parentheses, the
//! left hand's finger and the strokes of tremolo picking.

use tabslinger_core::{Accent, Address, Beat, LeftFinger, Note, Tremolo};

use crate::beams::Direction;
use crate::bravura;
use crate::draw_item::{DrawItem, Point};
use crate::ink::glyph_bounds;
use crate::metrics::{STAFF_BOTTOM, T};
use crate::notation::{HeadLayout, PreparedBeat};
use crate::stacking::MarkClass;

#[cfg(test)]
mod tests;

const STACCATO: (char, char) = ('\u{E4A2}', '\u{E4A3}');
const ACCENT: (char, char) = ('\u{E4A0}', '\u{E4A1}');
const HEAVY_ACCENT: (char, char) = ('\u{E4AC}', '\u{E4AD}');
const PAREN_LEFT: char = '\u{E0F5}';
const PAREN_RIGHT: char = '\u{E0F6}';
const TREMOLO: [char; 3] = ['\u{E220}', '\u{E221}', '\u{E222}'];
/// Room a parenthesis takes beside its head.
const PAREN_ROOM: f64 = 0.45;
/// From a head to the middle of its staccato dot.
const DOT_DISTANCE: f64 = 1.0;
const DOT_HEIGHT: f64 = 0.34;
/// Room between a sign and what is nearer the head, and between a sign and the staff.
const SIGN_GAP: f64 = 0.25;
const FINGER_GAP: f64 = 0.25;
/// Height of a finger digit and the room between two in a column.
const FINGER_HEIGHT: f64 = 1.0;
/// Room a tremolo keeps from the head, and past it to the flag or beams.
const STROKE_CLEAR: f64 = 1.0;
/// Room between the strokes and the flag or beams.
const STROKE_GAP: f64 = 0.4;
/// How far strokes reach from the column: the stem and half a stroke.
const STROKE_REACH: f64 = 1.2;
/// Height of one, two and three strokes.
const STROKE_HEIGHTS: [f64; 3] = [0.75, 1.5, 2.23];

/// One glyph by a beat's notes, `dx` from the column.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sign {
    pub(crate) class: MarkClass,
    codepoint: char,
    dx: f64,
    y: f64,
    /// The string of the note it belongs to.
    string: u8,
}

impl Sign {
    pub(crate) fn item(&self, column: f64, address: Address) -> DrawItem {
        DrawItem::Glyph {
            origin: Point {
                x: column + self.dx,
                y: self.y,
            },
            codepoint: self.codepoint,
            em: bravura::EM,
            address: Some(Address {
                string: Some(self.string),
                ..address
            }),
        }
    }

    /// Whether it stands left of the column's centre.
    pub(crate) fn is_left(&self) -> bool {
        self.dx < 0.0
    }
}

/// How many strokes a tremolo has: one for eighths, three for thirty-seconds.
pub(crate) fn strokes(beat: &Beat) -> usize {
    match beat.marks.tremolo {
        None => 0,
        Some(Tremolo::Eighth) => 1,
        Some(Tremolo::Sixteenth) => 2,
        Some(Tremolo::ThirtySecond) => 3,
    }
}

/// How much longer than usual a stem is to hold its tremolo strokes. `flagged` is the depth
/// that flags or beams take from the stem's end.
pub(crate) fn extra_stem(strokes: usize, flagged: f64) -> f64 {
    let Some(&height) = strokes
        .checked_sub(1)
        .and_then(|index| STROKE_HEIGHTS.get(index))
    else {
        return 0.0;
    };
    (STROKE_CLEAR + height + flagged + STROKE_GAP - 3.5).max(0.0)
}

/// The depth a flag and a beam stack take from the end of a stem.
pub(crate) fn flag_depth(count: usize) -> f64 {
    count
        .checked_sub(1)
        .map_or(0.0, |more| 1.5 + 0.75 * more as f64)
}

pub(crate) fn beam_depth(count: usize) -> f64 {
    count
        .checked_sub(1)
        .map_or(0.0, |more| bravura::BEAM_THICKNESS + 0.75 * more as f64)
}

/// Add the signs of `beat` to its notation. `direction` is its stem's; a whole note has the
/// direction its stem would have.
pub(crate) fn add(prepared: &mut PreparedBeat, beat: &Beat, direction: Direction) {
    if prepared.heads.is_empty() {
        return;
    }
    let notes: Vec<Note> = beat.content.notes().collect();
    parentheses(prepared, &notes);
    fingers(prepared, &notes);
    articulations(prepared, &notes, direction);
    if prepared.strokes > 0 {
        // Strokes reach out from the stem on either side of the head.
        prepared.left = prepared.left.max(STROKE_REACH);
        prepared.right = prepared.right.max(STROKE_REACH);
    }
}

fn note_on<'a>(notes: &'a [Note], head: &HeadLayout) -> Option<&'a Note> {
    notes.iter().find(|note| note.string == head.string)
}

fn parentheses(prepared: &mut PreparedBeat, notes: &[Note]) {
    let ghosts: Vec<(u8, f64, f64, f64)> = prepared
        .heads
        .iter()
        .filter(|head| note_on(notes, head).is_some_and(|note| note.marks.ghost))
        .map(|head| {
            let right = head.pen_x + head.glyph.glyph.ink_width;
            (head.string, head.pen_x, right, head.y)
        })
        .collect();
    if ghosts.is_empty() {
        return;
    }
    // Accidentals and dots step out past the parentheses.
    for head in &mut prepared.heads {
        if let Some(accidental) = &mut head.accidental {
            accidental.pen_x -= PAREN_ROOM;
        }
        for dot in &mut head.dots {
            dot.pen_x += PAREN_ROOM;
        }
    }
    let dotted = prepared.heads.iter().any(|head| !head.dots.is_empty());
    for (string, left, right, y) in ghosts {
        let sign = |codepoint, dx| Sign {
            class: MarkClass::Parentheses,
            codepoint,
            dx,
            y,
            string,
        };
        prepared.signs.push(sign(PAREN_LEFT, left - PAREN_ROOM));
        prepared.signs.push(sign(PAREN_RIGHT, right + 0.17));
        prepared.left = prepared.left.max(PAREN_ROOM - left);
        prepared.right = prepared.right.max(right + PAREN_ROOM);
    }
    prepared.left += PAREN_ROOM * f64::from(u8::from(has_accidental(prepared)));
    prepared.right += PAREN_ROOM * f64::from(u8::from(dotted));
}

fn has_accidental(prepared: &PreparedBeat) -> bool {
    prepared.heads.iter().any(|head| head.accidental.is_some())
}

/// The digits left of the chord, each level with its head, in as few columns as they fit.
fn fingers(prepared: &mut PreparedBeat, notes: &[Note]) {
    let mut wanted: Vec<(f64, u8, char, f64)> = prepared
        .heads
        .iter()
        .filter_map(|head| {
            let finger = note_on(notes, head)?.marks.left_finger?;
            let (codepoint, width) = finger_glyph(finger);
            Some((head.y, head.string, codepoint, width))
        })
        .collect();
    if wanted.is_empty() {
        return;
    }
    wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut right = -prepared.left - FINGER_GAP;
    while !wanted.is_empty() {
        let mut lowest = f64::NEG_INFINITY;
        let mut widest = 0.0_f64;
        let mut rest = Vec::new();
        for (y, string, codepoint, width) in wanted {
            if y - lowest < FINGER_HEIGHT {
                rest.push((y, string, codepoint, width));
                continue;
            }
            lowest = y;
            widest = widest.max(width);
            prepared.signs.push(Sign {
                class: MarkClass::LeftFinger,
                codepoint,
                // The ink starts a little right of the pen.
                dx: right - width - 0.08,
                y: y + FINGER_HEIGHT / 2.0,
                string,
            });
        }
        right -= widest + FINGER_GAP;
        wanted = rest;
    }
    prepared.left = -right - FINGER_GAP;
}

/// A finger's digit and the width of its ink.
fn finger_glyph(finger: LeftFinger) -> (char, f64) {
    match finger {
        LeftFinger::Thumb => ('\u{ED16}', 0.82),
        LeftFinger::Index => ('\u{ED11}', 0.47),
        LeftFinger::Middle => ('\u{ED12}', 0.81),
        LeftFinger::Ring => ('\u{ED13}', 0.74),
        LeftFinger::Little => ('\u{ED14}', 0.78),
    }
}

/// Staccato next to the head away from the stem, the accent beyond it and outside the staff.
fn articulations(prepared: &mut PreparedBeat, notes: &[Note], direction: Direction) {
    let staccato = notes.iter().any(|note| note.marks.staccato);
    let accent = notes
        .iter()
        .filter_map(|note| note.marks.accent)
        .max_by_key(|accent| matches!(accent, Accent::Heavy));
    if !staccato && accent.is_none() {
        return;
    }
    // +1 under the heads, -1 over them.
    let side = -direction.q();
    let outer = prepared
        .heads
        .iter()
        .max_by(|a, b| (side * a.y).total_cmp(&(side * b.y)))
        .expect("the beat has a head");
    let centre = outer.pen_x + outer.glyph.glyph.ink_width / 2.0;
    let (head_y, string) = (outer.y, outer.string);
    let mut edge = head_y + side * 0.5;
    let mut signs = Vec::new();
    let mut place = |codepoints: (char, char), middle_of_ink: f64| {
        let codepoint = if side < 0.0 {
            codepoints.0
        } else {
            codepoints.1
        };
        let ink = glyph_bounds(Point { x: 0.0, y: 0.0 }, codepoint, bravura::EM)
            .expect("articulations have boxes");
        signs.push(Sign {
            class: MarkClass::Articulation,
            codepoint,
            dx: centre - ink.width / 2.0 - ink.at.x,
            y: middle_of_ink - ink.at.y - ink.height / 2.0,
            string,
        });
    };
    if staccato {
        let mut middle = head_y + side * DOT_DISTANCE;
        let on_line = (T - 0.1..=STAFF_BOTTOM + 0.1).contains(&middle)
            && (middle - T - (middle - T).round()).abs() < 0.1;
        if on_line {
            middle += side * 0.5;
        }
        place(STACCATO, middle);
        edge = middle + side * DOT_HEIGHT / 2.0;
    }
    if let Some(accent) = accent {
        let glyphs = match accent {
            Accent::Normal => ACCENT,
            Accent::Heavy => HEAVY_ACCENT,
        };
        let near = edge + side * SIGN_GAP;
        let outside = if side < 0.0 {
            near.min(T - SIGN_GAP)
        } else {
            near.max(STAFF_BOTTOM + SIGN_GAP)
        };
        place(glyphs, outside + side * 0.5);
    }
    let width = 0.68;
    prepared.left = prepared.left.max(width - centre);
    prepared.right = prepared.right.max(centre + width);
    prepared.signs.extend(signs);
}

/// How far the staccato and accents of a beat reach on the side `side` (+1 under the heads),
/// or None without any there.
pub(crate) fn reach(prepared: &PreparedBeat, side: f64) -> Option<f64> {
    prepared
        .signs
        .iter()
        .filter(|sign| sign.class == MarkClass::Articulation)
        .filter_map(|sign| glyph_bounds(Point { x: 0.0, y: sign.y }, sign.codepoint, bravura::EM))
        .map(|ink| {
            if side < 0.0 {
                ink.at.y
            } else {
                ink.at.y + ink.height
            }
        })
        .filter(|&edge| {
            let head = prepared.heads.iter().map(|head| head.y);
            head.clone().all(|y| side * (edge - y) > 0.0)
        })
        .reduce(|a, b| if side * a > side * b { a } else { b })
}

/// The strokes of a tremolo, through the stem `(x, end y)` or by a whole note.
pub(crate) fn tremolo(
    prepared: &PreparedBeat,
    strokes: usize,
    stem: Option<(f64, f64)>,
    column: f64,
    address: Address,
) -> Option<DrawItem> {
    let index = strokes.checked_sub(1)?;
    let height = *STROKE_HEIGHTS.get(index)?;
    let heads = prepared.heads.iter().map(|head| head.y);
    let (top, bottom) = (
        heads.clone().fold(f64::INFINITY, f64::min),
        heads.fold(f64::NEG_INFINITY, f64::max),
    );
    let (x, middle) = match stem {
        Some((x, end)) => {
            // Between the head nearest the end and the flag or beams.
            let upward = end < top;
            let (near, q) = if upward { (top, -1.0) } else { (bottom, 1.0) };
            let from = near + q * STROKE_CLEAR;
            let taken = if prepared.flag.is_some() {
                flag_depth(prepared.beam_count)
            } else {
                beam_depth(prepared.beam_count)
            };
            let to = end - q * (taken + STROKE_GAP);
            (x, (from + to) / 2.0)
        }
        None => {
            // A whole note: where its stem would point.
            let upward = top > T + 2.0;
            let middle = if upward {
                top - STROKE_CLEAR - height / 2.0
            } else {
                bottom + STROKE_CLEAR + height / 2.0
            };
            (column, middle)
        }
    };
    Some(DrawItem::Glyph {
        origin: Point { x, y: middle },
        codepoint: TREMOLO[index],
        em: bravura::EM,
        address: Some(address),
    })
}
