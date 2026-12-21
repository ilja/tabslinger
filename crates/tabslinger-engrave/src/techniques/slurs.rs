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
/// Gap between a slur and the end of a stem or a beam.
const STEM_GAP: f64 = 0.35;

pub(crate) fn draw(system: &System<'_>, links: &[Link], ink: &mut Ink) {
    let mut lettered = Vec::new();
    let mut slurred: Vec<&Link> = links
        .iter()
        .filter(|link| link.voice == system.voice)
        .filter(|link| link.kind.is_slurred() && touches(system, link))
        .collect();
    slurred.sort_by_key(|link| (link.from.string, link.from.bar, link.from.beat));
    for link in &slurred {
        // Chords share one letter, over their highest string.
        let first = !lettered.contains(&(link.from.bar, link.from.beat));
        lettered.push((link.from.bar, link.from.beat));
        let written = first && !lettered_before(system, links, link);
        tab_arc(system, link, written, ink);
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

/// Whether a voice before this one writes its letter where `link` would: over the same
/// string at the same time, which no hand plays twice.
fn lettered_before(system: &System<'_>, links: &[Link], link: &Link) -> bool {
    let column = |voice: usize, note: NoteAt| {
        system
            .all
            .iter()
            .find(|placed| (placed.voice, placed.bar, placed.beat) == (voice, note.bar, note.beat))
    };
    let Some(x) = column(link.voice, link.from).map(|placed| placed.x) else {
        return false;
    };
    let writes = |other: &Link| {
        // A chord's letter stands over its highest string only.
        other.kind.is_slurred()
            && !links.iter().any(|higher| {
                higher.kind.is_slurred()
                    && higher.voice == other.voice
                    && (higher.from.bar, higher.from.beat) == (other.from.bar, other.from.beat)
                    && higher.from.string < other.from.string
            })
    };
    links.iter().any(|other| {
        other.voice < link.voice
            && other.from.string == link.from.string
            && column(other.voice, other.from).is_some_and(|placed| (placed.x - x).abs() < 1e-9)
            && writes(other)
    })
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
fn letter_x(system: &System<'_>, link: &Link, (from_x, to_x): (f64, f64), width: f64) -> f64 {
    let start = system.beat(link.from.bar, link.from.beat);
    // Past what another voice writes beside the first number.
    let shared_end = start.and_then(|from| system.shared_column_end(from.x));
    let gap_start = shared_end.map_or(from_x, |right_edge| from_x.max(right_edge));
    let gap_end = start
        .and_then(|from| system.next_column(from.x))
        .map_or(to_x, |left_edge| to_x.min(left_edge + 0.15));
    let middle = (gap_start + gap_end) / 2.0;
    shared_end.map_or(middle, |_| middle.max(gap_start + width / 2.0))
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
    let middle = letter_x(system, link, (from_x, to_x), width);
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
            let stem = stem_of(beat, x)?;
            Some(SlurHead {
                x,
                y: head.y,
                stem,
                stem_x: stem_tip(system, beat).map(|tip| tip.x),
                beat: beat.prepared?,
            })
        })
        .collect();
    let Some(first_head) = heads.first() else {
        return;
    };
    let last_head = heads.last().expect("the run has a head");
    let (first_x, last_x) = (first_head.x, last_head.x);
    // A voice that shares its bar takes its own side. Alone, the slur goes below the heads
    // only when every stem points up.
    let side = first_head.beat.side.map_or_else(
        || {
            if heads.iter().all(|head| head.stem == Direction::Up) {
                1.0
            } else {
                -1.0
            }
        },
        Direction::q,
    );
    // A run that starts or ends on another system reaches out from the heads drawn here.
    // At an end whose stem stands on the slur's side, the slur starts past the stem.
    let from = Point {
        x: if system.range.contains(&first.from.bar) {
            first_head
                .stem_in_the_way(side)
                .map_or(first_x + 0.2, |stem| (stem + STEM_GAP).max(first_x + 0.2))
        } else {
            first_x - STUB
        },
        y: first_head.past(side),
    };
    let to = Point {
        x: if system.range.contains(&last.to.bar) {
            last_head
                .stem_in_the_way(side)
                .map_or(last_x - 0.2, |stem| (stem - STEM_GAP).min(last_x - 0.2))
        } else {
            (last_x + STUB).min(system.right)
        },
        y: last_head.past(side),
    };
    let span = (to.x - from.x).max(0.1);
    let mut bulge = (0.3 * span.sqrt()).clamp(0.6, 1.6);
    let between = between(system, first.from, last.to, side);
    bulge = bulge_past(&between, from, to, side).max(bulge);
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
    stem_x: Option<f64>,
    beat: &'a PreparedBeat,
}

impl SlurHead<'_> {
    /// The x of its stem, when a slur on side `side` would meet it.
    fn stem_in_the_way(&self, side: f64) -> Option<f64> {
        self.stem_x.filter(|_| self.stem.q() == side)
    }

    /// The y that clears the head and its staccato or accent on side `side`.
    fn past(&self, side: f64) -> f64 {
        let near = self.y + side * HEAD_GAP;
        match note_signs::reach(self.beat, side).map(|edge| edge + side * SIGN_GAP) {
            Some(beyond) if side * beyond > side * near => beyond,
            _ => near,
        }
    }
}

/// What a slur from `from` to `to` passes on the way: the end of each stem on its side, and
/// otherwise the outer notehead.
fn between(system: &System<'_>, from: NoteAt, to: NoteAt, side: f64) -> Vec<Point> {
    system
        .beats
        .iter()
        .filter(|beat| {
            let at = (beat.bar, beat.beat);
            at > (from.bar, from.beat) && at < (to.bar, to.beat)
        })
        .filter_map(|beat| {
            let prepared = beat.prepared?;
            let head = prepared
                .heads
                .iter()
                .max_by(|a, b| (side * a.y).total_cmp(&(side * b.y)))?;
            let x = beat.x + head.pen_x + head.glyph.glyph.ink_width / 2.0;
            match stem_tip(system, beat) {
                Some(tip) if stem_of(beat, x).is_some_and(|stem| stem.q() == side) => Some(Point {
                    x: tip.x,
                    y: tip.y + side * STEM_GAP,
                }),
                _ => Some(Point {
                    x,
                    y: head.y + side * HEAD_GAP,
                }),
            }
        })
        .collect()
}

/// How deep a slur from `from` to `to` has to bulge to pass every point.
fn bulge_past(points: &[Point], from: Point, to: Point, side: f64) -> f64 {
    points
        .iter()
        .map(|point| {
            let share = ((point.x - from.x) / (to.x - from.x)).clamp(0.15, 0.85);
            let chord = from.y + (to.y - from.y) * share;
            side * (point.y - chord) / (4.0 * share * (1.0 - share))
        })
        .fold(0.0, f64::max)
}

fn stem_tip(system: &System<'_>, beat: &PlacedBeat<'_>) -> Option<Point> {
    let prepared = beat.prepared?;
    let dx = prepared
        .stem
        .map(|stem| stem.x)
        .or(prepared.stem_anchor.map(|anchor| anchor.centre_x))?;
    system.stems.iter().find_map(|item| match item {
        DrawItem::Line { to, .. } if (to.x - beat.x - dx).abs() < 1e-6 => Some(*to),
        _ => None,
    })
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
