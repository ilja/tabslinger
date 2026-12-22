//! Keeping the voices that start together apart: heads step sideways, rests move up or
//! down, and tab numbers on one string stand side by side.

use tabslinger_core::{Beat, STRING_COUNT};

use crate::beams::{Direction, single_stem};
use crate::beat_spacing::mask_width;
use crate::bravura;
use crate::draw_item::{Bounds, Point};
use crate::ink::glyph_bounds;
use crate::metrics::T;
use crate::note_layout::PlacedHead;
use crate::note_signs::{PAREN_OVERHANG, PAREN_ROOM, whole_strokes};
use crate::techniques::sign_room;

/// Room between the noteheads of two voices that stand side by side.
const HEAD_GAP: f64 = 0.15;
/// Room between the numbers of two voices on one string.
const NUMBER_GAP: f64 = 0.15;
/// Half the height of a head in parentheses.
const GHOST_HALF: f64 = 0.75;
/// Half the width of tremolo strokes, and how far from the head they start.
const STROKE_HALF: f64 = 0.6;
const STROKE_START: f64 = 0.75;
/// Farther than any beam stands from its heads.
const BEAM_FAR: f64 = 100.0;
/// Slack for boxes that only touch.
const TOUCH: f64 = 0.02;

/// What one voice's heads take: the heads themselves, and their stem and flag.
pub(crate) struct Chord {
    heads: Vec<Head>,
    stem: Option<Stem>,
    /// The flag and the tremolo strokes, which other heads keep clear of.
    extras: Vec<Bounds>,
    has_strokes: bool,
}

#[derive(Clone, Copy)]
struct Head {
    left: f64,
    right: f64,
    y: f64,
    step: i16,
    /// Stands in parentheses, which reach a step further up and down.
    ghost: bool,
    /// How far its parenthesis reaches past `right`.
    overhang: f64,
    /// Heads of this kind in one place are one head.
    kind: (char, Option<tabslinger_core::Accidental>, u8),
}

#[derive(Clone, Copy)]
struct Stem {
    x: f64,
    up: bool,
    /// The top and bottom it can grow to.
    reach: (f64, f64),
}

/// How a voice's chord is written.
#[derive(Clone, Copy)]
pub(crate) struct Writing {
    pub(crate) direction: Direction,
    /// Where its stem points, or would point on a whole note.
    pub(crate) stem_direction: Direction,
    pub(crate) whole: bool,
    /// Zero for a beamed beat, whose flags are beams.
    pub(crate) flags: usize,
    pub(crate) beamed: bool,
    pub(crate) strokes: usize,
    pub(crate) dots: u8,
}

impl Chord {
    /// `ghosts` are the strings whose heads stand in parentheses.
    pub(crate) fn new((heads, ghosts): (&[PlacedHead], &[u8]), writing: Writing) -> Self {
        let single = (!writing.whole)
            .then(|| single_stem(heads, writing.direction, writing.flags, writing.strokes))
            .flatten();
        let stem = single.as_ref().map(|single| {
            let up = writing.direction == Direction::Up;
            let top = single.stem.from_y.min(single.stem.to_y);
            let bottom = single.stem.from_y.max(single.stem.to_y);
            Stem {
                x: single.stem.x,
                up,
                // Its beam is placed later and may be any way off.
                reach: match (writing.beamed, up) {
                    (false, _) => (top, bottom),
                    (true, true) => (top - BEAM_FAR, bottom),
                    (true, false) => (top, bottom + BEAM_FAR),
                },
            }
        });
        let flag = single.and_then(|single| single.flag).and_then(|flag| {
            let at = Point {
                x: flag.pen_x,
                y: flag.pen_y,
            };
            glyph_bounds(at, flag.codepoint, bravura::EM)
        });
        let heads = heads
            .iter()
            .map(|head| {
                let ghost = ghosts.contains(&head.raw.string);
                let room = if ghost { PAREN_ROOM } else { 0.0 };
                Head {
                    ghost,
                    overhang: if ghost { PAREN_OVERHANG } else { 0.0 },
                    left: head.pen_x - room,
                    right: head.pen_x + head.glyph.glyph.ink_width + room,
                    y: head.y,
                    step: head.raw.step,
                    kind: (
                        head.glyph.glyph.codepoint,
                        head.raw.alteration,
                        writing.dots,
                    ),
                }
            })
            .collect::<Vec<Head>>();
        let strokes = stem
            .filter(|_| writing.strokes > 0)
            .map(|stem| stem_strokes(stem, &heads));
        let whole = writing
            .whole
            .then(|| whole_note_strokes(&heads, writing))
            .flatten();
        let extras = flag.into_iter().chain(strokes).chain(whole).collect();
        Self {
            heads,
            stem,
            extras,
            has_strokes: writing.strokes > 0,
        }
    }

    /// The boxes of its noteheads.
    pub(crate) fn head_boxes(&self) -> impl Iterator<Item = Bounds> + '_ {
        self.heads.iter().map(|head| {
            let half = if head.ghost { GHOST_HALF } else { 0.5 };
            Bounds {
                at: Point {
                    x: head.left,
                    y: head.y - half,
                },
                width: head.right + head.overhang - head.left,
                height: 2.0 * half,
            }
        })
    }

    fn widest(&self) -> f64 {
        self.heads
            .iter()
            .map(|head| head.right + head.overhang - head.left)
            .fold(0.0, f64::max)
    }

    fn moved(&mut self, dx: f64) {
        for head in &mut self.heads {
            head.left += dx;
            head.right += dx;
        }
        if let Some(stem) = &mut self.stem {
            stem.x += dx;
        }
        for extra in &mut self.extras {
            extra.at.x += dx;
        }
    }

    fn meets(&self, other: &Chord) -> bool {
        let heads_meet = self.heads.iter().any(|a| {
            other.heads.iter().any(|b| {
                // A parenthesis has no slack: it is thin and reaches its box.
                let slack = if a.ghost || b.ghost { 0.0 } else { TOUCH };
                let beside = a.left >= b.right + b.overhang - slack
                    || b.left >= a.right + a.overhang - slack;
                let reach = if a.ghost || b.ghost { 2 } else { 1 };
                !beside && (a.step - b.step).abs() <= reach && !one_head(a, b)
            })
        });
        heads_meet
            || self.stem_crosses(other)
            || other.stem_crosses(self)
            || self.stems_merge(other)
            || self.extras.iter().any(|a| {
                // Without slack: strokes are as wide as their boxes.
                other.extras.iter().any(|b| {
                    a.at.x < b.at.x + b.width
                        && b.at.x < a.at.x + a.width
                        && a.at.y < b.at.y + b.height
                        && b.at.y < a.at.y + a.height
                })
            })
            || self.extras_cover(other)
            || other.extras_cover(self)
    }

    /// Whether this stem runs through a head of `other`.
    fn stem_crosses(&self, other: &Chord) -> bool {
        self.stem.is_some_and(|stem| {
            other.heads.iter().any(|head| {
                stem.x > head.left - 0.05
                    && stem.x < head.right + 0.05
                    && head.y > stem.reach.0 + 0.5
                    && head.y < stem.reach.1 - 0.5
            })
        })
    }

    /// Two stems of one direction on one line read as one.
    fn stems_merge(&self, other: &Chord) -> bool {
        matches!((self.stem, other.stem), (Some(a), Some(b))
            if a.up == b.up && (a.x - b.x).abs() < 0.3
                && a.reach.0 < b.reach.1 && b.reach.0 < a.reach.1)
    }

    fn extras_cover(&self, other: &Chord) -> bool {
        self.extras.iter().any(|extra| {
            other.heads.iter().any(|head| {
                let half = if head.ghost { GHOST_HALF } else { 0.5 };
                extra.at.x < head.right - TOUCH
                    && head.left < extra.at.x + extra.width - TOUCH
                    && extra.at.y < head.y + half - TOUCH
                    && head.y - half < extra.at.y + extra.height - TOUCH
            })
        })
    }
}

/// The room of the tremolo strokes on a stem, between the head at its start and its end.
fn stem_strokes(stem: Stem, heads: &[Head]) -> Bounds {
    let (from, to) = stem.reach;
    let (top, bottom) = if stem.up {
        // An x head holds its stem higher than the strokes start.
        let highest = heads
            .iter()
            .map(|head| head.y)
            .fold(f64::INFINITY, f64::min);
        (from, (to - STROKE_START).max(highest - STROKE_START))
    } else {
        (from + STROKE_START, to)
    };
    Bounds {
        at: Point {
            x: stem.x - STROKE_HALF,
            y: top,
        },
        width: 2.0 * STROKE_HALF,
        height: (bottom - top).max(0.0),
    }
}

/// The box of the tremolo strokes by a whole note.
fn whole_note_strokes(heads: &[Head], writing: Writing) -> Option<Bounds> {
    let q = writing.stem_direction.q();
    let head = heads
        .iter()
        .max_by(|a, b| (q * a.y).total_cmp(&(q * b.y)))?;
    let (top, height) = whole_strokes(head.y, writing.stem_direction, writing.strokes)?;
    Some(Bounds {
        at: Point {
            x: (head.left + head.right) / 2.0 - STROKE_HALF,
            y: top,
        },
        width: 2.0 * STROKE_HALF,
        height,
    })
}

/// A unison of the same written value is drawn as one head with a stem each way.
fn one_head(a: &Head, b: &Head) -> bool {
    a.step == b.step
        && a.kind == b.kind
        && a.kind.0 != bravura::NOTEHEAD_WHOLE.glyph.codepoint
        && (a.left - b.left).abs() < TOUCH
}

/// How far each chord steps aside, the first one never. Voices come in their order.
pub(crate) fn offsets(chords: Vec<Chord>) -> Vec<f64> {
    let mut placed: Vec<Chord> = Vec::with_capacity(chords.len());
    let mut offsets = Vec::with_capacity(chords.len());
    for mut chord in chords {
        let widest = placed
            .iter()
            .map(Chord::widest)
            .fold(chord.widest(), f64::max);
        let mut step = widest + HEAD_GAP;
        // Strokes are wider than a narrow head, and two stems' strokes must not meet.
        if chord.has_strokes || placed.iter().any(|other| other.has_strokes) {
            step = step.max(2.0 * STROKE_HALF);
        }
        let mut at = 0.0;
        for dx in [0.0, 1.0, -1.0, 2.0, -2.0, 3.0, -3.0].map(|steps| steps * step) {
            chord.moved(dx - at);
            at = dx;
            if !placed.iter().any(|other| chord.meets(other)) {
                break;
            }
        }
        offsets.push(at);
        placed.push(chord);
    }
    offsets
}

/// The box of a glyph at pen `x`, `y`.
fn ink_of(x: f64, y: f64, codepoint: char) -> Bounds {
    glyph_bounds(Point { x, y }, codepoint, bravura::EM).expect("rests have boxes")
}

/// Where the rest of a voice on `side` stands: two spaces out from its usual line, and
/// further while it meets the noteheads and rests in `taken`.
pub(crate) fn rest_y(
    (pen_x, usual, codepoint): (f64, f64, char),
    side: Direction,
    taken: &[Bounds],
) -> (f64, Bounds) {
    let q = side.q();
    let mut y = usual + 2.0 * q;
    // Ends, since every step takes it further from a finite set of boxes.
    loop {
        let rest = ink_of(pen_x, y, codepoint);
        let in_the_way = taken.iter().any(|other| {
            rest.at.x < other.at.x + other.width
                && other.at.x < rest.at.x + rest.width
                && rest.at.y < other.at.y + other.height - TOUCH
                && other.at.y + TOUCH < rest.at.y + rest.height
        });
        if !in_the_way {
            return (y, rest);
        }
        y += q;
    }
}

/// The ledger line a whole or half rest needs outside the staff.
pub(crate) fn rest_ledger(y: f64, graphics: usize) -> Option<f64> {
    (graphics <= 1 && !(T - 0.1..=T + 4.1).contains(&y)).then_some(y)
}

/// Where the numbers of each beat stand on the tab, by string, from the column: voices that
/// share a string stand side by side with their signs, the rest in the column. Also the
/// width of the widest run of numbers.
pub(crate) fn tab_offsets(beats: &[&Beat]) -> (Vec<[f64; STRING_COUNT as usize]>, f64) {
    let mut offsets = vec![[0.0; STRING_COUNT as usize]; beats.len()];
    let mut widest = 0.0_f64;
    for string in 1..=STRING_COUNT {
        // Each voice's beat, the room of its number and of the signs beside it.
        let numbers: Vec<(usize, f64, (f64, f64))> = beats
            .iter()
            .enumerate()
            .flat_map(|(index, beat)| {
                let notes = beat.content.notes();
                notes
                    .filter(move |note| note.string == string)
                    .map(move |note| (index, mask_width(note.fret), sign_room(note)))
            })
            .collect();
        match numbers[..] {
            [] => {}
            [(_, mask, _)] => widest = widest.max(mask),
            _ => {
                let taken =
                    |(_, mask, (before, after)): &(usize, f64, (f64, f64))| before + mask + after;
                let total: f64 = numbers.iter().map(taken).sum::<f64>()
                    + NUMBER_GAP * (numbers.len() - 1) as f64;
                widest = widest.max(total);
                let mut left = -total / 2.0;
                for number @ &(index, mask, (before, _)) in &numbers {
                    offsets[index][usize::from(string - 1)] = left + before + mask / 2.0;
                    left += taken(number) + NUMBER_GAP;
                }
            }
        }
    }
    (offsets, widest)
}
