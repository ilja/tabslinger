//! Grace notes: small notes before their beat, with stems up on the staff, small numbers on
//! the tab, and the arc, slide or bend that leads on from each.

use tabslinger_core::{Address, Beat, Fret, GraceLength, GraceNote, GraceTransition, NotatedNote};

use crate::beat_spacing::{fret_token, mask_width};
use crate::bravura::{self, Glyph};
use crate::curves::{arrow_head, tapered};
use crate::draw_item::{DrawItem, LineRole, Point, Segment, TextRole};
use crate::metrics::{FRET_SIZE, MASK_HEIGHT, T, string_y};
use crate::note_layout::{accidental_glyph, ledger_levels};
use crate::techniques::line;

#[cfg(test)]
mod tests;

/// The size of grace notes beside full ones.
const SCALE: f64 = 0.66;
const EM: f64 = bravura::EM * SCALE;
const HALF_HEAD: f64 = 1.18 * SCALE / 2.0;
const STEM: f64 = 2.5;
const STEM_THICKNESS: f64 = 0.1;
/// Room between the last grace note and the beat.
const BEFORE_MAIN: f64 = 0.7;
/// Room between two grace notes.
const BETWEEN: f64 = 0.55;
/// Extra room for a slide line or a bend arrow.
const LINE_ROOM: f64 = 0.9;
/// How far a lone flag reaches past its head.
const FLAG_OVERHANG: f64 = 0.45;
const ACCIDENTAL_GAP: f64 = 0.15;
const BEAM_THICKNESS: f64 = bravura::BEAM_THICKNESS * SCALE;
const BEAM_STEP: f64 = (bravura::BEAM_THICKNESS + bravura::BEAM_SPACING) * SCALE;
const STUB_BEAM: f64 = 0.7;
const LINE_THICKNESS: f64 = 0.13;
const TAB_SCALE: f64 = 0.72;

/// One grace note as it is drawn, `dx` from its beat's column to the centre of its head.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GraceHead {
    note: GraceNote,
    step: i16,
    accidental: Option<Glyph>,
    dx: f64,
}

/// Place the grace notes of a beat whose own ink reaches `main_before` left of its column.
/// Returns them with the room the whole beat then needs on its left.
pub(crate) fn place(
    notes: Vec<(GraceNote, NotatedNote)>,
    main_before: f64,
) -> (Vec<GraceHead>, f64) {
    if notes.is_empty() {
        return (Vec::new(), 0.0);
    }
    let lone = notes.len() == 1;
    let mut right = -(main_before + BEFORE_MAIN);
    let mut heads: Vec<GraceHead> = notes
        .into_iter()
        .rev()
        .map(|(note, notated)| {
            let accidental = notated.accidental.map(accidental_glyph);
            if matches!(
                note.transition,
                Some(GraceTransition::Slide | GraceTransition::Bend)
            ) {
                right -= LINE_ROOM;
            }
            if lone {
                right -= FLAG_OVERHANG;
            }
            let half = half_width(note.fret);
            let dx = right - half;
            let sign = accidental.map_or(0.0, |glyph| glyph.ink_width * SCALE + ACCIDENTAL_GAP);
            right = dx - half - sign - BETWEEN;
            GraceHead {
                note,
                step: notated.pitch.map_or(8, |pitch| pitch.staff_step()),
                accidental,
                dx,
            }
        })
        .collect();
    heads.reverse();
    // Ledger lines reach a little past the heads.
    let ledger = bravura::LEGER_LINE_EXTENSION * SCALE;
    (heads, ledger - (right + BETWEEN))
}

/// Half the width of the head or the tab number, whichever is wider.
fn half_width(fret: Fret) -> f64 {
    HALF_HEAD.max(mask_width(fret) * TAB_SCALE / 2.0)
}

/// What the grace notes of one beat paint, in the plain positions of the staves.
#[derive(Default)]
pub(crate) struct GraceInk {
    pub(crate) ledgers: Vec<DrawItem>,
    pub(crate) glyphs: Vec<DrawItem>,
    pub(crate) stems: Vec<DrawItem>,
    pub(crate) beams: Vec<DrawItem>,
    /// The slash through a stem.
    pub(crate) slash: Vec<DrawItem>,
    /// Slurs and slide lines on the staff, which reach on to the next note.
    pub(crate) staff: Vec<DrawItem>,
    pub(crate) masks: Vec<DrawItem>,
    pub(crate) frets: Vec<DrawItem>,
    pub(crate) tab: Vec<DrawItem>,
}

impl GraceInk {
    pub(crate) fn staff_items(&self) -> impl Iterator<Item = &DrawItem> {
        [
            &self.ledgers,
            &self.glyphs,
            &self.stems,
            &self.beams,
            &self.slash,
        ]
        .into_iter()
        .flatten()
    }

    pub(crate) fn tab_items(&self) -> impl Iterator<Item = &DrawItem> {
        [&self.masks, &self.tab].into_iter().flatten()
    }
}

/// Where a transition goes: the next note on the staff and on the tab.
#[derive(Clone, Copy)]
struct Target {
    head: Point,
    /// The left of the head with its accidental.
    head_left: f64,
    /// Where a slur ends under it.
    slur_y: f64,
    number: Point,
    number_left: f64,
}

/// The note of the beat that the last grace note leads to.
pub(crate) struct MainNote {
    pub(crate) string: u8,
    pub(crate) head: Point,
    pub(crate) head_left: f64,
    /// Where a slur ends under it, past what stands below the head.
    pub(crate) slur_y: f64,
    pub(crate) fret: Fret,
}

/// Draw the grace notes of `beat`, whose column is at `x` and whose notes are `main`.
pub(crate) fn draw(
    heads: &[GraceHead],
    beat: &Beat,
    x: f64,
    main: &[MainNote],
    address: Address,
) -> GraceInk {
    let mut ink = GraceInk::default();
    let address = Some(address);
    let centres: Vec<Point> = heads
        .iter()
        .map(|head| Point {
            x: x + head.dx,
            y: T + f64::from(head.step) / 2.0,
        })
        .collect();
    for (head, &centre) in heads.iter().zip(&centres) {
        staff_head(head, centre, address, &mut ink);
        tab_number(head, centre.x, address, &mut ink);
    }
    let tips = stems(heads, &centres, address, &mut ink);
    if !beat.marks.grace_on_beat
        && let (Some(first), Some(&tip)) = (centres.first(), tips.first())
    {
        let stem = stem_x(first.x);
        ink.slash.push(line(
            Point {
                x: stem - 0.55,
                y: tip + 1.55,
            },
            Point {
                x: stem + 0.75,
                y: tip + 0.45,
            },
            LINE_THICKNESS,
            None,
            address,
        ));
    }
    for (index, head) in heads.iter().enumerate() {
        let Some(kind) = head.note.transition else {
            continue;
        };
        let target = match heads.get(index + 1) {
            Some(next) => Some(grace_target(next, centres[index + 1])),
            None => main_target(main, head.note.string.get(), x),
        };
        if let Some(target) = target {
            transition(head, centres[index], kind, target, address, &mut ink);
        }
    }
    ink
}

fn grace_target(next: &GraceHead, centre: Point) -> Target {
    let sign = next
        .accidental
        .map_or(0.0, |glyph| glyph.ink_width * SCALE + ACCIDENTAL_GAP);
    Target {
        head: centre,
        head_left: centre.x - HALF_HEAD - sign,
        slur_y: centre.y + 0.75,
        number: Point {
            x: centre.x,
            y: string_y(next.note.string.get()),
        },
        number_left: centre.x - mask_width(next.note.fret) * TAB_SCALE / 2.0,
    }
}

/// The beat's note on `string`, or its nearest one.
fn main_target(main: &[MainNote], string: u8, x: f64) -> Option<Target> {
    let note = main
        .iter()
        .min_by_key(|note| note.string.abs_diff(string))?;
    Some(Target {
        head: note.head,
        head_left: note.head_left,
        slur_y: note.slur_y,
        number: Point {
            x,
            y: string_y(note.string),
        },
        number_left: x - mask_width(note.fret) / 2.0,
    })
}

fn stem_x(centre: f64) -> f64 {
    centre + HALF_HEAD - STEM_THICKNESS / 2.0
}

fn staff_head(head: &GraceHead, centre: Point, address: Option<Address>, ink: &mut GraceInk) {
    let glyph = |x, codepoint| DrawItem::Glyph {
        origin: Point { x, y: centre.y },
        codepoint,
        em: EM,
        address,
    };
    for level in ledger_levels(head.step) {
        let y = T + f64::from(level) / 2.0;
        let reach = HALF_HEAD + bravura::LEGER_LINE_EXTENSION * SCALE;
        ink.ledgers.push(DrawItem::Line {
            from: Point {
                x: centre.x - reach,
                y,
            },
            to: Point {
                x: centre.x + reach,
                y,
            },
            role: LineRole::Ledger,
            thickness: bravura::LEGER_LINE_THICKNESS,
            address,
        });
    }
    let codepoint = match head.note.fret {
        Fret::Muted => bravura::NOTEHEAD_X_BLACK.glyph.codepoint,
        Fret::Number(_) => bravura::NOTEHEAD_BLACK.glyph.codepoint,
    };
    ink.glyphs.push(glyph(centre.x - HALF_HEAD, codepoint));
    if let Some(sign) = head.accidental {
        let left = centre.x - HALF_HEAD - ACCIDENTAL_GAP - sign.ink_width * SCALE;
        ink.glyphs.push(glyph(left, sign.codepoint));
    }
}

fn tab_number(head: &GraceHead, x: f64, address: Option<Address>, ink: &mut GraceInk) {
    let y = string_y(head.note.string.get());
    let width = mask_width(head.note.fret) * TAB_SCALE;
    let height = MASK_HEIGHT * TAB_SCALE;
    ink.masks.push(DrawItem::Rect {
        at: Point {
            x: x - width / 2.0,
            y: y - height / 2.0,
        },
        width,
        height,
        address,
    });
    ink.frets.push(DrawItem::Text {
        at: Point { x, y: y + 0.42 },
        role: TextRole::Fret,
        value: fret_token(head.note.fret),
        size: FRET_SIZE * TAB_SCALE,
        address,
    });
}

/// How many flags or beams a length has.
fn flag_count(length: GraceLength) -> usize {
    match length {
        GraceLength::Sixteenth => 2,
        GraceLength::ThirtySecond => 3,
        GraceLength::SixtyFourth => 4,
    }
}

/// Stems up with a flag on a lone note and beams on a chain. Returns the stem ends.
fn stems(
    heads: &[GraceHead],
    centres: &[Point],
    address: Option<Address>,
    ink: &mut GraceInk,
) -> Vec<f64> {
    let stem = |ink: &mut GraceInk, centre: Point, tip: f64| {
        let x = stem_x(centre.x);
        ink.stems.push(DrawItem::Line {
            from: Point {
                x,
                y: centre.y - 0.11,
            },
            to: Point { x, y: tip },
            role: LineRole::Stem,
            thickness: STEM_THICKNESS,
            address,
        });
    };
    if let ([head], [centre]) = (heads, centres) {
        let flag = &bravura::FLAGS[flag_count(head.note.length) - 1];
        let pen_y = centre.y - STEM;
        let tip = pen_y - flag.stem_up_nw_y.max(0.0) * SCALE;
        stem(ink, *centre, tip);
        ink.glyphs.push(DrawItem::Glyph {
            origin: Point {
                x: stem_x(centre.x) - STEM_THICKNESS / 2.0,
                y: pen_y,
            },
            codepoint: flag.up,
            em: EM,
            address,
        });
        return vec![tip];
    }
    let (Some(first), Some(last)) = (centres.first(), centres.last()) else {
        return Vec::new();
    };
    let (x0, span) = (stem_x(first.x), stem_x(last.x) - stem_x(first.x));
    let slope = (0.5 * (last.y - first.y)).clamp(-0.5, 0.5) / span;
    let level = centres
        .iter()
        .map(|centre| centre.y - STEM - slope * (stem_x(centre.x) - x0))
        .fold(f64::INFINITY, f64::min);
    let beam_y = |x: f64| level + slope * (x - x0);
    let tips: Vec<f64> = centres
        .iter()
        .map(|centre| beam_y(stem_x(centre.x)))
        .collect();
    for (&centre, &tip) in centres.iter().zip(&tips) {
        stem(ink, centre, tip);
    }
    let counts: Vec<usize> = heads
        .iter()
        .map(|head| flag_count(head.note.length))
        .collect();
    let xs: Vec<f64> = centres.iter().map(|centre| stem_x(centre.x)).collect();
    for (from, to, depth) in beam_spans(&xs, &counts) {
        let drop = depth as f64 * BEAM_STEP;
        let corner = |x: f64, below: f64| Point {
            x,
            y: beam_y(x) + drop + below,
        };
        let (from, to) = (from - STEM_THICKNESS / 2.0, to + STEM_THICKNESS / 2.0);
        ink.beams.push(DrawItem::Beam {
            corners: [
                corner(from, 0.0),
                corner(to, 0.0),
                corner(to, BEAM_THICKNESS),
                corner(from, BEAM_THICKNESS),
            ],
            address,
        });
    }
    tips
}

/// The beams of a chain as (from x, to x, depth). A note alone at a depth gets a stub toward
/// its neighbour.
fn beam_spans(xs: &[f64], counts: &[usize]) -> Vec<(f64, f64, usize)> {
    let mut spans = Vec::new();
    let deepest = counts.iter().copied().max().unwrap_or(0);
    for depth in 0..deepest {
        let mut start = 0;
        while start < xs.len() {
            if counts[start] <= depth {
                start += 1;
                continue;
            }
            let mut end = start;
            while end + 1 < xs.len() && counts[end + 1] > depth {
                end += 1;
            }
            spans.push(match (start == end, start) {
                (false, _) => (xs[start], xs[end], depth),
                (true, 0) => (xs[start], xs[start] + STUB_BEAM, depth),
                (true, _) => (xs[start] - STUB_BEAM, xs[start], depth),
            });
            start = end + 1;
        }
    }
    spans
}

fn transition(
    head: &GraceHead,
    centre: Point,
    kind: GraceTransition,
    target: Target,
    address: Option<Address>,
    ink: &mut GraceInk,
) {
    let y = string_y(head.note.string.get());
    let start = centre.x + mask_width(head.note.fret) * TAB_SCALE / 2.0;
    let rises = target.number.y < y || target.head.y < centre.y;
    match kind {
        GraceTransition::Slide => {
            let climb = if rises { 0.3 } else { -0.3 };
            ink.tab.push(line(
                Point {
                    x: start + 0.1,
                    y: y + climb,
                },
                Point {
                    x: target.number_left - 0.1,
                    y: target.number.y - climb,
                },
                LINE_THICKNESS,
                None,
                address,
            ));
            ink.staff.push(line(
                Point {
                    x: centre.x + HALF_HEAD + 0.15,
                    y: centre.y,
                },
                Point {
                    x: target.head_left - 0.15,
                    y: target.head.y,
                },
                LINE_THICKNESS,
                None,
                address,
            ));
            return;
        }
        GraceTransition::Legato => ink.tab.push(DrawItem::Polygon {
            points: tapered(
                // Over the numbers, so that the arc keeps its width between close ones.
                Point {
                    x: centre.x + 0.2,
                    y: y - 0.75,
                },
                Point {
                    x: target.number.x - 0.3,
                    y: target.number.y - 0.85,
                },
                0.4,
                0.08,
                0.18,
            ),
            address,
        }),
        GraceTransition::Bend => {
            let tip = Point {
                x: target.number_left - 0.3,
                y: y - 1.6,
            };
            ink.tab.push(DrawItem::Stroke {
                start: Point { x: start + 0.05, y },
                segments: vec![Segment::Quad(
                    Point { x: tip.x, y },
                    Point {
                        x: tip.x,
                        y: tip.y + 0.5,
                    },
                )],
                thickness: LINE_THICKNESS,
                dash: None,
                address,
            });
            ink.tab.push(DrawItem::Polygon {
                points: arrow_head(tip, true),
                address,
            });
        }
    }
    // Stems are up, so the slur runs under the heads.
    ink.staff.push(DrawItem::Polygon {
        points: tapered(
            Point {
                x: centre.x,
                y: centre.y + 0.6,
            },
            Point {
                x: target.head.x,
                y: target.slur_y,
            },
            -0.5,
            0.08,
            0.18,
        ),
        address,
    });
}
