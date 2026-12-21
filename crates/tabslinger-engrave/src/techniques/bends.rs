//! Bend arrows on the tab: up, held, released and pre-bent, with the size at each peak.

use tabslinger_core::{BendCurve, CurvePoint, Note};

use crate::curves::arrow_head;
use crate::draw_item::{DrawItem, Point, Segment, TextRole};
use crate::metrics::string_y;
use crate::stacking::{Mark, MarkClass};
use crate::techniques::{Ink, PlacedBeat, System, line, text};
use crate::text_width::text_width;

const THICKNESS: f64 = 0.17;
const DASH: (f64, f64) = (0.3, 0.3);
const LABEL_SIZE: f64 = 1.2;
/// Height of the box above the tab, and the arrow tips above its bottom.
const BOX_HEIGHT: f64 = 2.2;
const TIP_LIFT: f64 = 0.85;
/// Label baseline above its arrow tip.
const LABEL_LIFT: f64 = 0.3;
/// How much lower the smallest bend of a curve peaks than the largest.
const PEAK_STEP: f64 = 1.0;
/// Where a stroke stops under its arrow head.
const HEAD_OVERLAP: f64 = 0.6;
/// Least width of a bend.
const MIN_RUN: f64 = 3.0;
/// Room before the next column.
const END_GAP: f64 = 1.4;
/// How much higher the arrows of another curve of a chord peak, and how much further left.
const TIER_LIFT: f64 = 2.0;
pub(crate) const TIER_SHIFT: f64 = 2.3;

/// The points of one bend in x, with the levels still to be set.
struct Bend {
    start: f64,
    end: f64,
    string: f64,
    points: Vec<CurvePoint>,
    highest: i8,
    address: Option<tabslinger_core::Address>,
}

/// The strings of a chord that bend the same way. Their arrows meet and share the sizes.
struct Strings {
    curve: BendCurve,
    /// From the highest string down.
    notes: Vec<Note>,
}

impl Bend {
    fn x(&self, point: CurvePoint) -> f64 {
        self.start + (self.end - self.start) * f64::from(point.time) / 12.0
    }

    /// The y of a pitch when the highest one peaks at `tip`.
    fn level(&self, tip: f64, quarter_tones: i8) -> f64 {
        if quarter_tones == 0 {
            return self.string;
        }
        let short = f64::from(self.highest - quarter_tones) / f64::from(self.highest);
        tip + short * PEAK_STEP
    }

    fn moves_after(&self, index: usize) -> bool {
        let value = self.points[index].quarter_tones;
        self.points[index..]
            .iter()
            .any(|point| point.quarter_tones != value)
    }
}

/// The bent notes of a beat, by curve, the group with the highest string first.
fn bent(beat: &PlacedBeat<'_>) -> Vec<Strings> {
    let mut groups: Vec<Strings> = Vec::new();
    for note in beat.notes() {
        let Some(curve) = note.marks.bend.filter(|curve| highest_of(curve) > 0) else {
            continue;
        };
        match groups.iter_mut().find(|group| group.curve == curve) {
            Some(group) => group.notes.push(note),
            None => groups.push(Strings {
                curve,
                notes: vec![note],
            }),
        }
    }
    groups
}

/// The share of the run at which a curve reaches its highest pitch, after the start.
fn peak_share(curve: &BendCurve) -> f64 {
    let highest = highest_of(curve);
    let peak = curve
        .points()
        .iter()
        .find(|point| point.quarter_tones == highest);
    f64::from(peak.map_or(12, |point| point.time.max(3))) / 12.0
}

/// The arrows of every bent note. Each further curve of a chord peaks a tier lower and
/// further right, so that its sizes stay apart from those above it.
pub(crate) fn draw(system: &System<'_>, beat: &PlacedBeat<'_>, ink: &mut Ink) {
    let groups = bent(beat);
    if groups.is_empty() {
        return;
    }
    let start = beat.right_edge() + 0.15;
    let last = (groups.len() - 1) as f64;
    let reach = (beat.end - END_GAP - last * TIER_SHIFT).max(start + MIN_RUN);
    let mut right = start;
    let mut tiers = Vec::with_capacity(groups.len());
    for (index, group) in groups.into_iter().enumerate() {
        let aside = index as f64 * TIER_SHIFT / peak_share(&group.curve);
        let end = (reach + aside).min(system.right - 1.2);
        right = right.max(end);
        let arrows: Vec<Bend> = group
            .notes
            .iter()
            .map(|note| Bend {
                start,
                end,
                string: string_y(note.string),
                points: group.curve.points().to_vec(),
                highest: highest_of(&group.curve),
                address: beat.note_address(note.string),
            })
            .collect();
        tiers.push((last - index as f64, arrows));
    }
    let right = right + text_width(TextRole::BoldItalic, "full", LABEL_SIZE) / 2.0;
    ink.marks.push(Mark {
        class: MarkClass::Bend,
        left: start - 0.8,
        right: right.min(system.right),
        height: BOX_HEIGHT + last * TIER_LIFT,
        bar: beat.bar,
        beat: beat.beat,
        draw: Box::new(move |bottom| {
            let mut drawn = Vec::new();
            for (tier, arrows) in &tiers {
                let tip = bottom - TIP_LIFT - tier * TIER_LIFT;
                for (index, arrow) in arrows.iter().enumerate() {
                    // The sizes are written once.
                    let own = items(arrow, tip)
                        .into_iter()
                        .filter(|item| index == 0 || !matches!(item, DrawItem::Text { .. }));
                    drawn.extend(own);
                }
            }
            drawn
        }),
    });
}

fn highest_of(curve: &BendCurve) -> i8 {
    curve
        .points()
        .iter()
        .map(|point| point.quarter_tones)
        .max()
        .unwrap_or(0)
}

fn items(bend: &Bend, tip: f64) -> Vec<DrawItem> {
    let mut items = Vec::new();
    let first = bend.points[0];
    if first.quarter_tones > 0 {
        // Bent before it is picked: straight up beside the number.
        let x = bend.start + 0.4;
        let top = bend.level(tip, first.quarter_tones);
        arrow(
            &mut items,
            bend,
            Point {
                x,
                y: bend.string - 0.3,
            },
            Segment::Line(Point {
                x,
                y: top + HEAD_OVERLAP,
            }),
            Point { x, y: top },
        );
        items.push(label(bend, x, top, first.quarter_tones));
    }
    for (index, pair) in bend.points.windows(2).enumerate() {
        let (from, to) = (pair[0], pair[1]);
        let start = Point {
            x: bend
                .x(from)
                .max(bend.start + if first.quarter_tones > 0 { 0.4 } else { 0.0 }),
            y: bend.level(tip, from.quarter_tones),
        };
        let end = Point {
            x: bend.x(to),
            y: bend.level(tip, to.quarter_tones),
        };
        if from.quarter_tones == to.quarter_tones {
            if from.quarter_tones > 0 && bend.moves_after(index) {
                items.push(line(start, end, THICKNESS, Some(DASH), bend.address));
            }
            continue;
        }
        let overlap = if end.y < start.y {
            HEAD_OVERLAP
        } else {
            -HEAD_OVERLAP
        };
        let shaft = Point {
            x: end.x,
            y: end.y + overlap,
        };
        let segment = Segment::Quad(
            Point {
                x: end.x,
                y: start.y,
            },
            shaft,
        );
        arrow(&mut items, bend, start, segment, end);
        if to.quarter_tones > 0 {
            items.push(label(bend, end.x, end.y, to.quarter_tones));
        }
    }
    items
}

/// A stroke that ends in a head at `tip`.
fn arrow(items: &mut Vec<DrawItem>, bend: &Bend, start: Point, segment: Segment, tip: Point) {
    let (Segment::Line(end) | Segment::Quad(_, end)) = segment;
    items.push(DrawItem::Stroke {
        start,
        segments: vec![segment],
        thickness: THICKNESS,
        dash: None,
        address: bend.address,
    });
    items.push(DrawItem::Polygon {
        points: arrow_head(tip, end.y > tip.y),
        address: bend.address,
    });
}

fn label(bend: &Bend, x: f64, tip: f64, quarter_tones: i8) -> DrawItem {
    let value = if quarter_tones == 4 {
        "full".to_string()
    } else {
        tones(quarter_tones)
    };
    text(
        x,
        tip - LABEL_LIFT,
        TextRole::BoldItalic,
        &value,
        LABEL_SIZE,
        bend.address,
    )
}

/// Quarter tones as whole tones: "½", "1¼", "-2".
pub(crate) fn tones(quarter_tones: i8) -> String {
    let sign = if quarter_tones < 0 { "-" } else { "" };
    let size = quarter_tones.unsigned_abs();
    let whole = size / 4;
    let part = ["", "\u{BC}", "\u{BD}", "\u{BE}"][usize::from(size % 4)];
    match (whole, part) {
        (0, "") => "0".to_string(),
        (0, part) => format!("{sign}{part}"),
        (whole, part) => format!("{sign}{whole}{part}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bend_sizes_are_written_in_whole_tones() {
        let sizes: Vec<String> = [1, 2, 3, 4, 6, 12, -8, -2].map(tones).to_vec();
        assert_eq!(sizes, ["¼", "½", "¾", "1", "1½", "3", "-2", "-½"]);
    }
}
