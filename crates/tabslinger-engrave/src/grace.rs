//! Grace notes: small notes before their beat, with stems up on the staff, small numbers on
//! the tab, and the arc, slide or bend that leads on from each.

use tabslinger_core::{Address, Beat, Fret, GraceNote, GraceTransition, NotatedNote};

use crate::beat_spacing::{fret_token, mask_width};
use crate::bravura::{self, Glyph};
use crate::draw_item::{DrawItem, LineRole, Point, TextRole};
use crate::metrics::{FRET_SIZE, MASK_HEIGHT, T, string_y};
use crate::note_layout::{accidental_glyph, ledger_levels};
use crate::techniques::line;

use stems::stems;
use transitions::{grace_target, main_target, transition};

mod notate;
mod stems;
#[cfg(test)]
mod tests;
mod transitions;

pub(crate) use notate::add_grace;

/// The size of grace notes beside full ones.
const SCALE: f64 = 0.66;
const EM: f64 = bravura::EM * SCALE;
const HALF_HEAD: f64 = 1.18 * SCALE / 2.0;
const STEM_THICKNESS: f64 = 0.1;
/// Room between the last grace note and the beat.
const BEFORE_MAIN: f64 = 0.7;
/// Room between two grace notes.
const BETWEEN: f64 = 0.55;
/// Extra room for a slide line or a bend arrow.
const LINE_ROOM: f64 = 0.9;
/// Room for a line that stops short of another voice's grace notes, and its gap to them.
const STOPPED_ROOM: f64 = 0.9;
const STOPPED_GAP: f64 = 0.15;
/// How far a lone flag reaches past its head.
const FLAG_OVERHANG: f64 = 0.45;
const ACCIDENTAL_GAP: f64 = 0.15;
const LINE_THICKNESS: f64 = 0.13;
const TAB_SCALE: f64 = 0.72;

/// One grace note as it is drawn, `dx` from its beat's column to the centre of its head.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GraceHead {
    note: GraceNote,
    step: i16,
    accidental: Option<Glyph>,
    dx: f64,
    /// Where the line to the main note ends early, short of another voice's grace notes.
    stop: Option<f64>,
}

/// Place the grace notes of a beat whose own ink reaches `main_before` left of its column.
/// Returns them with the room the whole beat then needs on its left. `inner` is the room of
/// another voice's grace notes, which stand between these and the column.
pub(crate) fn place(
    notes: Vec<(GraceNote, NotatedNote)>,
    main_before: f64,
    inner: Option<f64>,
) -> (Vec<GraceHead>, f64) {
    if notes.is_empty() {
        return (Vec::new(), 0.0);
    }
    let lone = notes.len() == 1;
    let mut right = -(main_before + BEFORE_MAIN);
    let leads_on = notes
        .last()
        .is_some_and(|(note, _)| note.transition.is_some());
    let mut stop = inner.filter(|_| leads_on).map(|inner| -inner - STOPPED_GAP);
    if stop.is_some() {
        right -= STOPPED_ROOM;
    }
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
                // Only the note nearest the column leads on to the main note.
                stop: stop.take(),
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
            None => main_target(main, head.note.string.get(), x)
                .map(|target| head.stop.map_or(target, |stop| target.stopped_at(x + stop))),
        };
        if let Some(target) = target {
            transition(head, centres[index], kind, target, address, &mut ink);
        }
    }
    ink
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
