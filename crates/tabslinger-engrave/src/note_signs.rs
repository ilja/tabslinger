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
pub(crate) const PAREN_ROOM: f64 = 0.45;
/// From a head to the right parenthesis, and the width of its ink.
const PAREN_AFTER: f64 = 0.17;
const PAREN_WIDTH: f64 = 0.436;
/// How far the right parenthesis reaches past its room.
pub(crate) const PAREN_OVERHANG: f64 = PAREN_AFTER + PAREN_WIDTH - PAREN_ROOM;
/// From a head to the middle of its staccato dot.
const DOT_DISTANCE: f64 = 1.0;
const DOT_HEIGHT: f64 = 0.34;
/// How far a staccato or accent reaches from the middle of its head.
const ARTICULATION_REACH: f64 = 0.68;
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
pub(crate) const STROKE_REACH: f64 = 1.2;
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

/// Add the signs of `beat` to its notation.
pub(crate) fn add(prepared: &mut PreparedBeat, beat: &Beat) {
    if prepared.heads.is_empty() {
        return;
    }
    let notes: Vec<Note> = beat.content.notes().collect();
    let direction = prepared.stem_direction;
    parentheses(prepared, &notes);
    fingers(prepared, &notes);
    if prepared.side.is_none() {
        // Opposite the stem, next to the head.
        let side = -direction.q();
        if let Some(head) = outer_head(prepared, side) {
            let signs = articulations(&notes, side, head);
            make_room(prepared, &signs, head.0);
            prepared.signs.extend(signs);
        }
    } else if notes
        .iter()
        .any(|note| note.marks.staccato || note.marks.accent.is_some())
        && let Some((centre, ..)) = outer_head(prepared, -direction.q())
    {
        // They go past the stem, whose end the beams decide: only reserve their width.
        prepared.left = prepared.left.max(ARTICULATION_REACH - centre);
        prepared.right = prepared.right.max(centre + ARTICULATION_REACH);
    }
    if prepared.strokes > 0
        && let Some((centre, ..)) = outer_head(prepared, -direction.q())
    {
        // Strokes reach out from the stem on either side of the head, which may stand aside.
        // The tab numbers keep their room at the column.
        prepared.left = prepared.left.max(STROKE_REACH - centre.min(0.0));
        prepared.right = prepared.right.max(STROKE_REACH + centre.max(0.0));
    }
}

fn note_on<'a>(notes: &'a [Note], head: &HeadLayout) -> Option<&'a Note> {
    notes.iter().find(|note| note.string == head.string)
}

fn parentheses(prepared: &mut PreparedBeat, notes: &[Note]) {
    let ghosts = ghost_heads(prepared, notes);
    if ghosts.is_empty() {
        return;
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
        prepared.signs.push(sign(PAREN_RIGHT, right + PAREN_AFTER));
        prepared.left = prepared.left.max(PAREN_ROOM - left);
        prepared.right = prepared.right.max(right + PAREN_ROOM);
    }
    prepared.left += PAREN_ROOM * f64::from(u8::from(has_accidental(prepared)));
    prepared.right += PAREN_ROOM * f64::from(u8::from(dotted));
}

/// The string, sides and height of each ghost head. Heads on one spot share one, around the
/// widest of them.
fn ghost_heads(prepared: &PreparedBeat, notes: &[Note]) -> Vec<(u8, f64, f64, f64)> {
    let mut ghosts: Vec<(u8, f64, f64, f64)> = Vec::new();
    let heads = prepared
        .heads
        .iter()
        .filter(|head| note_on(notes, head).is_some_and(|note| note.marks.ghost));
    for head in heads {
        let (left, right) = (head.pen_x, head.pen_x + head.glyph.glyph.ink_width);
        let shared = ghosts.iter_mut().find(|(_, other_left, other_right, y)| {
            *y == head.y && left < *other_right && *other_left < right
        });
        match shared {
            Some((_, other_left, other_right, _)) => {
                *other_left = other_left.min(left);
                *other_right = other_right.max(right);
            }
            None => ghosts.push((head.string, left, right, head.y)),
        }
    }
    ghosts
}

/// Step the accidentals and dots of a beat out past the parentheses of its column.
pub(crate) fn make_way_for_parentheses(prepared: &mut PreparedBeat) {
    for head in &mut prepared.heads {
        if let Some(accidental) = &mut head.accidental {
            accidental.pen_x -= PAREN_ROOM;
        }
        for dot in &mut head.dots {
            dot.pen_x += PAREN_ROOM;
        }
    }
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

/// The centre, height and string of the head nearest side `side`.
fn outer_head(prepared: &PreparedBeat, side: f64) -> Option<(f64, f64, u8)> {
    let head = prepared
        .heads
        .iter()
        .max_by(|a, b| (side * a.y).total_cmp(&(side * b.y)))?;
    let centre = head.pen_x + head.glyph.glyph.ink_width / 2.0;
    Some((centre, head.y, head.string))
}

fn make_room(prepared: &mut PreparedBeat, signs: &[Sign], centre: f64) {
    if !signs.is_empty() {
        prepared.left = prepared.left.max(ARTICULATION_REACH - centre);
        prepared.right = prepared.right.max(centre + ARTICULATION_REACH);
    }
}

/// The staccato and accent of a voice that shares its bar: on its side, past the end of the
/// stem at `tip`, or past the outer head of a whole note, and past the heads and rests of
/// every voice in the column, which reach to `column`.
pub(crate) fn at_stem(
    prepared: &PreparedBeat,
    beat: &Beat,
    tip: Option<f64>,
    column: &[f64],
) -> Vec<Sign> {
    let Some(side) = prepared.side.map(Direction::q) else {
        return Vec::new();
    };
    let Some((centre, y, string)) = outer_head(prepared, side) else {
        return Vec::new();
    };
    let notes: Vec<Note> = beat.content.notes().collect();
    // The tip counts as half a head past the stem's end.
    let from = tip.map_or(y, |tip| tip - side * 0.4);
    let from = column.iter().fold(from, |from, &other| {
        if side * other > side * from {
            other
        } else {
            from
        }
    });
    articulations(&notes, side, (centre, from, string))
}

/// Staccato next to `y` on side `side` (+1 under, -1 over), the accent beyond it and outside
/// the staff.
fn articulations(notes: &[Note], side: f64, (centre, y, string): (f64, f64, u8)) -> Vec<Sign> {
    let staccato = notes.iter().any(|note| note.marks.staccato);
    let accent = notes
        .iter()
        .filter_map(|note| note.marks.accent)
        .max_by_key(|accent| matches!(accent, Accent::Heavy));
    let mut edge = y + side * 0.5;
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
        let mut middle = y + side * DOT_DISTANCE;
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
    signs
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

/// The top and height of the strokes by a whole note whose outer head is at `head_y`, on the
/// side its stem would point. None without strokes.
pub(crate) fn whole_strokes(
    head_y: f64,
    direction: Direction,
    strokes: usize,
) -> Option<(f64, f64)> {
    let height = *STROKE_HEIGHTS.get(strokes.checked_sub(1)?)?;
    let top = match direction {
        Direction::Up => head_y - STROKE_CLEAR - height,
        Direction::Down => head_y + STROKE_CLEAR,
    };
    Some((top, height))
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
    let codepoint = *TREMOLO.get(index)?;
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
            // A whole note: by the head its stem would point away from.
            let direction = prepared.stem_direction;
            let (centre, y, _) = outer_head(prepared, direction.q())?;
            let (top, height) = whole_strokes(y, direction, strokes)?;
            (column + centre, top + height / 2.0)
        }
    };
    Some(DrawItem::Glyph {
        origin: Point { x, y: middle },
        codepoint,
        em: bravura::EM,
        address: Some(address),
    })
}
