//! Slurs in the staff and the arcs with H, P or sl. over the tab numbers.

use crate::beams::Direction;
use crate::curves::tapered;
use crate::draw_item::{DrawItem, Point, TextRole};
use crate::metrics::string_y;
use crate::notation::PreparedBeat;
use crate::note_signs;
use crate::techniques::links::{Link, LinkKind, NoteAt};
use crate::techniques::{Ink, PlacedBeat, System, text};

/// Ends and apex of a tab arc above its string.
const ARC_END: f64 = 0.9;
const ARC_BULGE: f64 = 0.55;
/// Baseline of the letter above its string.
const LETTER_LIFT: f64 = 1.72;
const LETTER_SIZE: f64 = 1.1;
/// How far a tab arc runs when its other note is on another system.
const STUB: f64 = 2.5;
/// Gap between a notehead and the end of its slur.
const HEAD_GAP: f64 = 0.75;
/// Gap between a staccato or accent and a slur.
const SIGN_GAP: f64 = 0.25;

pub(crate) fn draw(system: &System<'_>, links: &[Link], ink: &mut Ink) {
    let mut lettered = Vec::new();
    let mut slurred: Vec<&Link> = links
        .iter()
        .filter(|link| link.kind.is_slurred() && touches(system, link))
        .collect();
    slurred.sort_by_key(|link| (link.from.string, link.from.bar, link.from.beat));
    for link in &slurred {
        // Chords share one letter, over their highest string.
        let first = !lettered.contains(&(link.from.bar, link.from.beat));
        lettered.push((link.from.bar, link.from.beat));
        tab_arc(system, link, first, ink);
    }
    let mut run: Vec<&Link> = Vec::new();
    for link in slurred {
        if run.last().is_some_and(|last| last.to != link.from) {
            staff_slur(system, &run, ink);
            run.clear();
        }
        run.push(link);
    }
    staff_slur(system, &run, ink);
}

fn touches(system: &System<'_>, link: &Link) -> bool {
    system.range.contains(&link.from.bar) || system.range.contains(&link.to.bar)
}

/// The x range of an arc between the two numbers, cut at the system's edges.
fn tab_span(system: &System<'_>, link: &Link) -> Option<(f64, f64)> {
    let beat = |note: NoteAt| system.beat(note.bar, note.beat);
    match (beat(link.from), beat(link.to)) {
        (Some(from), Some(to)) => Some((from.right_edge() - 0.15, to.left_edge() + 0.15)),
        (Some(from), None) => {
            let start = from.right_edge() - 0.15;
            Some((start, (start + STUB).min(system.right)))
        }
        (None, Some(to)) => {
            let end = to.left_edge() + 0.15;
            Some((end - STUB, end))
        }
        (None, None) => None,
    }
}

/// Where the letter of an arc stands: in the gap right after the first number, which stays
/// clear when the arc passes further beats.
fn letter_x(system: &System<'_>, link: &Link, (from_x, to_x): (f64, f64)) -> f64 {
    let gap_end = system
        .after(link.from.bar, link.from.beat)
        .map_or(to_x, |next| to_x.min(next.left_edge() + 0.15));
    (from_x + gap_end) / 2.0
}

fn tab_arc(system: &System<'_>, link: &Link, lettered: bool, ink: &mut Ink) {
    let Some((from_x, to_x)) = tab_span(system, link) else {
        return;
    };
    let y = string_y(link.from.string);
    let address = system
        .beat(link.from.bar, link.from.beat)
        .and_then(|beat| beat.note_address(link.from.string));
    ink.tab.push(DrawItem::Polygon {
        points: tapered(
            Point {
                x: from_x,
                y: y - ARC_END,
            },
            Point {
                x: to_x,
                y: y - ARC_END,
            },
            ARC_BULGE,
            0.08,
            0.2,
        ),
        address,
    });
    let letter = match link.kind {
        LinkKind::Hammer => "H",
        LinkKind::Pull => "P",
        LinkKind::LegatoSlide => "sl.",
        LinkKind::ShiftSlide => return,
    };
    // The letter stands where the arc starts; an arc that comes from another system has none.
    if !lettered || system.beat(link.from.bar, link.from.beat).is_none() {
        return;
    }
    let (role, width) = match link.kind {
        LinkKind::LegatoSlide => (TextRole::Italic, 1.5),
        _ => (TextRole::Label, 1.0),
    };
    let middle = letter_x(system, link, (from_x, to_x));
    let baseline = y - LETTER_LIFT;
    ink.masks.push(DrawItem::Rect {
        at: Point {
            x: middle - width / 2.0,
            y: baseline - 0.8,
        },
        width,
        height: 0.9,
        address: None,
    });
    ink.tab
        .push(text(middle, baseline, role, letter, LETTER_SIZE, address));
}

/// One slur over a run of notes on one string, from the first head to the last, on the side
/// away from the stems.
fn staff_slur(system: &System<'_>, run: &[&Link], ink: &mut Ink) {
    let (Some(first), Some(last)) = (run.first(), run.last()) else {
        return;
    };
    let string = first.from.string;
    let notes: Vec<NoteAt> = std::iter::once(first.from)
        .chain(run.iter().map(|link| link.to))
        .collect();
    let heads: Vec<SlurHead> = notes
        .iter()
        .filter_map(|note| {
            let beat = system.beat(note.bar, note.beat)?;
            let head = beat.head(string)?;
            let x = beat.x + head.pen_x + head.glyph.glyph.ink_width / 2.0;
            Some(SlurHead {
                x,
                y: head.y,
                stem: stem_of(beat, x)?,
                beat: beat.prepared?,
            })
        })
        .collect();
    let Some(first_head) = heads.first() else {
        return;
    };
    let last_head = heads.last().expect("the run has a head");
    let (first_x, last_x) = (first_head.x, last_head.x);
    // Below the heads only when every stem points up.
    let side = if heads.iter().all(|head| head.stem == Direction::Up) {
        1.0
    } else {
        -1.0
    };
    // A run that starts or ends on another system reaches out from the heads drawn here.
    let from = Point {
        x: if system.range.contains(&first.from.bar) {
            first_x + 0.2
        } else {
            first_x - STUB
        },
        y: first_head.end(side),
    };
    let to = Point {
        x: if system.range.contains(&last.to.bar) {
            last_x - 0.2
        } else {
            (last_x + STUB).min(system.right)
        },
        y: last_head.end(side),
    };
    let span = (to.x - from.x).max(0.1);
    let mut bulge = (0.3 * span.sqrt()).clamp(0.6, 1.6);
    // Deep enough to pass the heads between the ends.
    for head in heads.iter().skip(1).take(heads.len().saturating_sub(2)) {
        let share = ((head.x - from.x) / span).clamp(0.2, 0.8);
        let chord = from.y + (to.y - from.y) * share;
        let needed = side * (head.end(side) - chord);
        bulge = bulge.max(needed / (4.0 * share * (1.0 - share)));
    }
    let address = system
        .beat(first.from.bar, first.from.beat)
        .and_then(|beat| beat.note_address(string));
    // `tapered` lifts for a positive bulge.
    ink.staff.push(DrawItem::Polygon {
        points: tapered(from, to, -side * bulge, 0.1, 0.22),
        address,
    });
}

/// One head a slur runs over.
struct SlurHead<'a> {
    x: f64,
    y: f64,
    stem: Direction,
    beat: &'a PreparedBeat,
}

impl SlurHead<'_> {
    /// Where the slur passes it on side `side`: past the head and what stands beyond it.
    fn end(&self, side: f64) -> f64 {
        let beyond = note_signs::reach(self.beat, side).map(|edge| edge + side * SIGN_GAP);
        let near = self.y + side * HEAD_GAP;
        match beyond {
            Some(beyond) if side * beyond > side * near => beyond,
            _ => near,
        }
    }
}

/// An up stem stands right of its heads, a down stem left; a whole note has none.
fn stem_of(beat: &PlacedBeat<'_>, head_centre: f64) -> Option<Direction> {
    let prepared = beat.prepared?;
    let stem = prepared
        .stem
        .map(|stem| stem.x)
        .or(prepared.stem_anchor.map(|anchor| anchor.centre_x));
    Some(match stem {
        Some(x) if beat.x + x > head_centre => Direction::Up,
        _ => Direction::Down,
    })
}
