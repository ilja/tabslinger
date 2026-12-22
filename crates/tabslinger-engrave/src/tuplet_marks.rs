//! The number of each tuplet group, with a bracket when no beam covers exactly the group.

use crate::beams::{Direction, TupletPlan, beat_address};
use crate::bravura;
use crate::draw_item::{DrawItem, Point};
use crate::notation::{PreparedBeat, PreparedVoice};
use crate::stacking::{Mark, MarkClass};
use crate::techniques::line;

#[cfg(test)]
mod tests;

/// Height of the digits, and of the box of a sign.
const HEIGHT: f64 = 1.5;
const DIGIT_ADVANCES: [f64; 10] = [
    1.276, 0.984, 1.276, 1.184, 1.212, 1.268, 1.216, 1.212, 1.252, 1.216,
];
const FIRST_DIGIT: u32 = 0xE880;
const COLON: (char, f64) = ('\u{E88A}', 0.444);
/// The tuplets that print as their number alone.
const USUAL: [(u8, u8); 9] = [
    (3, 2),
    (5, 4),
    (6, 4),
    (7, 4),
    (9, 8),
    (10, 8),
    (11, 8),
    (12, 8),
    (13, 8),
];
const BRACKET_THICKNESS: f64 = 0.16;
/// Room between the number and each half of the bracket.
const GAP: f64 = 0.35;
/// How far the bracket reaches past the outer noteheads.
const OVERHANG: f64 = 0.15;
/// Shortest half of a bracket.
const SHORTEST_ARM: f64 = 0.5;

/// The signs of the tuplets of one voice, inner groups first. `beat_x` holds its beats,
/// and no bracket passes `bar_end`.
pub(crate) fn marks(
    bar: usize,
    prepared: &PreparedVoice,
    beat_x: &[f64],
    bar_end: f64,
) -> Vec<Mark> {
    let mut plans: Vec<&TupletPlan> = prepared.tuplets.iter().collect();
    plans.sort_by_key(|plan| std::cmp::Reverse(plan.group.level));
    plans
        .into_iter()
        .map(|plan| sign(bar, plan, prepared, (beat_x, bar_end)))
        .collect()
}

fn sign(
    bar: usize,
    plan: &TupletPlan,
    prepared: &PreparedVoice,
    (beat_x, bar_end): (&[f64], f64),
) -> Mark {
    let (first, last) = (plan.group.first_beat, plan.group.last_beat);
    let glyphs = ratio_glyphs(plan.group.n, plan.group.m);
    let digits: f64 = glyphs.iter().map(|(_, advance)| advance).sum();
    let (left, right) = if plan.beamed {
        // Over the middle of the beam, as narrow as the number.
        let stem = |beat: usize| {
            beat_x[beat]
                + prepared.beats[beat]
                    .stem_anchor
                    .map_or(0.0, |anchor| anchor.centre_x)
        };
        let centre = (stem(first) + stem(last)) / 2.0;
        (centre - digits / 2.0, centre + digits / 2.0)
    } else {
        let left = beat_x[first] + edges(&prepared.beats[first]).0 - OVERHANG;
        let right = beat_x[last] + edges(&prepared.beats[last]).1 + OVERHANG;
        let shortest = digits + 2.0 * (GAP + SHORTEST_ARM);
        let widened = (shortest - (right - left)).max(0.0) / 2.0;
        // A short group widened at the end of its bar moves back inside it.
        let past = (right + widened - bar_end).max(0.0);
        (left - widened - past, right + widened - past)
    };
    let upward = plan.direction == Direction::Up;
    let bracketed = !plan.beamed;
    let address = Some(beat_address(prepared.voice, bar, first));
    Mark {
        class: if upward {
            MarkClass::TupletAbove
        } else {
            MarkClass::TupletBelow
        },
        left,
        right,
        height: HEIGHT,
        bar,
        beat: first,
        draw: Box::new(move |edge| {
            let top = if upward { edge - HEIGHT } else { edge };
            let centre = (left + right) / 2.0;
            let mut x = centre - digits / 2.0;
            let mut items = Vec::new();
            for (codepoint, advance) in glyphs {
                items.push(DrawItem::Glyph {
                    origin: Point { x, y: top + HEIGHT },
                    codepoint,
                    em: bravura::EM,
                    address,
                });
                x += advance;
            }
            if bracketed {
                let middle = top + HEIGHT / 2.0;
                // The hooks point at the notes.
                let hook = if upward { top + HEIGHT } else { top };
                for (end, inner) in [
                    (left, centre - digits / 2.0 - GAP),
                    (right, centre + digits / 2.0 + GAP),
                ] {
                    let corner = Point { x: end, y: middle };
                    let stroke = |to| line(corner, to, BRACKET_THICKNESS, None, address);
                    items.push(stroke(Point {
                        x: inner,
                        y: middle,
                    }));
                    items.push(stroke(Point { x: end, y: hook }));
                }
            }
            items
        }),
    }
}

/// The left and right of a beat's noteheads or rest, from its column.
fn edges(beat: &PreparedBeat) -> (f64, f64) {
    if beat.rest.is_some() {
        return (-beat.left, beat.right);
    }
    beat.heads
        .iter()
        .map(|head| (head.pen_x, head.pen_x + head.glyph.glyph.ink_width))
        .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
        .unwrap_or((0.0, 0.0))
}

/// "n", or "n:m" when m is not the usual one, as digit glyphs with their advances.
fn ratio_glyphs(n: u8, m: u8) -> Vec<(char, f64)> {
    let mut glyphs = digit_glyphs(n);
    if !USUAL.contains(&(n, m)) {
        glyphs.push(COLON);
        glyphs.extend(digit_glyphs(m));
    }
    glyphs
}

fn digit_glyphs(number: u8) -> Vec<(char, f64)> {
    number
        .to_string()
        .bytes()
        .map(|byte| {
            let digit = byte - b'0';
            let codepoint = char::from_u32(FIRST_DIGIT + u32::from(digit))
                .expect("tuplet digits are contiguous");
            (codepoint, DIGIT_ADVANCES[usize::from(digit)])
        })
        .collect()
}
