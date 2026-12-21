//! From a point on a system to the beat and string there, and the box over a run of beats.

use crate::cursor::column_bounds;
use crate::draw_item::{Bounds, DrawItem, LineRole, Point, TextRole};
use crate::frame::SystemFrame;
use crate::metrics::{BASELINE_DELTA, TAB_STEP};
use crate::score_layout::{BeatColumn, SystemLayout};

/// Keeps a clamped point inside the half-open system area.
const INSIDE: f64 = 1e-6;

/// What a point of a system stands on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SystemHit {
    pub bar: usize,
    pub voice: usize,
    /// The beat in the voice, or the beat count at a short voice's append point.
    pub beat: usize,
    /// 1..=6 on the tab; None on the notation staff, which names no string.
    pub string: Option<u8>,
}

/// Above this y a point is on the notation staff, from it down on the tab.
fn tab_split(frame: &SystemFrame) -> f64 {
    (frame.staff_bottom() + frame.tab_top) / 2.0
}

/// Half the width and height of the room a note takes for a click.
const NOTE_REACH: (f64, f64) = (0.8, 0.6);

/// The voice of the note under `at`: `active` when it has one there, else the first other
/// voice that does. None where no note is.
pub fn voice_at(system: &SystemLayout, at: Point, active: usize) -> Option<usize> {
    let under: Vec<usize> = system
        .items
        .iter()
        .filter_map(|item| {
            let (centre, address) = match item {
                // Noteheads.
                DrawItem::Glyph {
                    origin,
                    codepoint: '\u{E0A0}'..='\u{E0FF}',
                    address,
                    ..
                } => (
                    Point {
                        x: origin.x + 0.59,
                        y: origin.y,
                    },
                    address,
                ),
                DrawItem::Text {
                    at,
                    role: TextRole::Fret,
                    address,
                    ..
                } => (
                    Point {
                        x: at.x,
                        y: at.y - BASELINE_DELTA,
                    },
                    address,
                ),
                _ => return None,
            };
            let near =
                (at.x - centre.x).abs() <= NOTE_REACH.0 && (at.y - centre.y).abs() <= NOTE_REACH.1;
            address.filter(|_| near).map(|address| address.voice)
        })
        .collect();
    if under.contains(&active) {
        Some(active)
    } else {
        under.first().copied()
    }
}

/// The beat column of voice `voice` nearest to `at` in the bar under it; None outside the
/// staves.
pub fn hit_test_system(system: &SystemLayout, at: Point, voice: usize) -> Option<SystemHit> {
    let frame = &system.frame;
    if !(0.0..frame.body).contains(&at.y) {
        return None;
    }
    let (bar, ..) = bar_spans(system)
        .into_iter()
        .find(|&(_, left, right)| (left..right).contains(&at.x))?;
    let column = system
        .columns
        .iter()
        .filter(|column| (column.bar, column.voice) == (bar, voice))
        .min_by(|a, b| (a.x - at.x).abs().total_cmp(&(b.x - at.x).abs()))?;
    let string = (at.y >= tab_split(frame))
        .then(|| ((at.y - frame.tab_top) / TAB_STEP).round().clamp(0.0, 5.0) as u8 + 1);
    Some(SystemHit {
        bar,
        voice,
        beat: column.beat,
        string,
    })
}

/// The point of the staves nearest to `at`, for a drag that left them.
pub fn clamp_to_system(system: &SystemLayout, at: Point) -> Point {
    let spans = bar_spans(system);
    let left = spans.first().map_or(at.x, |span| span.1);
    let right = spans.last().map_or(at.x, |span| span.2 - INSIDE);
    Point {
        x: at.x.max(left).min(right),
        y: at.y.clamp(0.0, system.frame.body - INSIDE),
    }
}

/// Each bar of the system with its left and right x: the distinct barline x values sorted,
/// opening barline first, so bar i spans xs[i]..xs[i+1].
pub fn bar_spans(system: &SystemLayout) -> Vec<(usize, f64, f64)> {
    let mut xs: Vec<f64> = system
        .items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Line {
                from,
                to,
                role: LineRole::Barline,
                ..
            } if (from.x - to.x).abs() < 1e-9 && (from.y - to.y).abs() > 1e-9 => Some(from.x),
            _ => None,
        })
        .collect();
    xs.sort_by(f64::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    system
        .bars
        .clone()
        .zip(xs.windows(2))
        .map(|(bar, pair)| (bar, pair[0], pair[1]))
        .collect()
}

/// Where a playhead stands `pos` whole notes into `bar`, between the columns of its beats and
/// the barlines; None when the bar is on another system. `onset` gives where the beat of a
/// column starts, and `length` is the bar's.
pub fn playhead_x(
    system: &SystemLayout,
    bar: usize,
    pos: f64,
    length: f64,
    onset: impl Fn(&BeatColumn) -> Option<f64>,
) -> Option<f64> {
    let (_, left, right) = bar_spans(system).into_iter().find(|span| span.0 == bar)?;
    let mut anchors: Vec<(f64, f64)> = system
        .columns
        .iter()
        .filter(|column| column.bar == bar)
        .filter_map(|column| Some((onset(column)?, column.x)))
        .filter(|&(at, _)| at < length)
        .collect();
    anchors.sort_by(|a, b| a.0.total_cmp(&b.0));
    anchors.dedup_by(|later, earlier| later.0 - earlier.0 < 1e-9);
    if anchors.first().is_none_or(|&(at, _)| at > 0.0) {
        anchors.insert(0, (0.0, left));
    }
    anchors.push((length, right));
    let next = anchors
        .partition_point(|&(at, _)| at <= pos)
        .clamp(1, anchors.len() - 1);
    let ((from, start), (to, end)) = (anchors[next - 1], anchors[next]);
    Some(start + (end - start) * ((pos - from) / (to - from)).clamp(0.0, 1.0))
}

/// One box over the columns of this system from beat `first` to beat `last` (bar, beat) of
/// voice `voice`, both included; None when the system holds none of them.
pub fn selection_bounds(
    system: &SystemLayout,
    voice: usize,
    first: (usize, usize),
    last: (usize, usize),
) -> Option<Bounds> {
    let mut selected = system
        .columns
        .iter()
        .filter(|column| {
            column.voice == voice && (first..=last).contains(&(column.bar, column.beat))
        })
        .map(|column| column_bounds(column.x, &system.frame));
    let mut bounds = selected.next()?;
    if let Some(end) = selected.next_back() {
        bounds.width = end.at.x + end.width - bounds.at.x;
    }
    Some(bounds)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_song::plain_sample;
    use crate::{LayoutOptions, ScoreLayout, layout_score};

    fn layout() -> ScoreLayout {
        layout_score(&plain_sample(), LayoutOptions::default())
    }

    fn column_x(system: &SystemLayout, bar: usize, beat: usize) -> f64 {
        system
            .columns
            .iter()
            .find(|column| column.bar == bar && column.beat == beat)
            .expect("column")
            .x
    }

    use crate::metrics::{BODY, TOP};

    fn hit(system: &SystemLayout, x: f64, y: f64) -> Option<(usize, usize, Option<u8>)> {
        hit_test_system(system, Point { x, y }, 0).map(|hit| (hit.bar, hit.beat, hit.string))
    }

    #[test]
    fn y_picks_the_nearest_tab_line_and_no_string_on_the_notation() {
        let layout = layout();
        let system = &layout.systems[0];
        let x = column_x(system, 0, 1);
        for string in 1..=6u8 {
            let line = TOP + f64::from(string - 1) * TAB_STEP;
            assert_eq!(hit(system, x, line), Some((0, 1, Some(string))));
        }
        let midway = TOP + 0.5 * TAB_STEP;
        assert_eq!(hit(system, x, midway - 0.01), Some((0, 1, Some(1))));
        assert_eq!(hit(system, x, midway + 0.01), Some((0, 1, Some(2))));
        let split = tab_split(&system.frame);
        assert_eq!(hit(system, x, split - 0.01), Some((0, 1, None)));
        assert_eq!(hit(system, x, split), Some((0, 1, Some(1))));
        assert_eq!(hit(system, x, BODY - 0.01), Some((0, 1, Some(6))));
        assert_eq!(hit(system, x, BODY), None);
        assert_eq!(hit(system, x, -0.01), None);
    }

    #[test]
    fn x_picks_the_nearest_column_of_the_bar_under_it() {
        let layout = layout();
        let system = &layout.systems[0];
        let spans = bar_spans(system);
        let y = TOP;
        let (_, left, barline) = spans[0];
        // The clef and time signature belong to the first beat.
        assert_eq!(hit(system, left + 1.0, y), Some((0, 0, Some(1))));
        assert_eq!(hit(system, left - 0.1, y), None);
        assert_eq!(hit(system, barline - 0.1, y), Some((0, 7, Some(1))));
        assert_eq!(hit(system, barline, y), Some((1, 0, Some(1))));
        // The short bar ends in its append column.
        let append = column_x(system, 3, 4);
        assert_eq!(hit(system, append, y), Some((3, 4, Some(1))));
        assert_eq!(hit(system, spans[3].2, y), None);
        assert_eq!(hit(system, f64::NAN, y), None);
    }

    #[test]
    fn a_point_outside_the_staves_clamps_to_their_edge() {
        let layout = layout();
        let system = &layout.systems[0];
        let low = clamp_to_system(system, Point { x: -5.0, y: 90.0 });
        assert_eq!(
            hit_test_system(system, low, 0).map(|hit| (hit.bar, hit.beat, hit.string)),
            Some((0, 0, Some(6)))
        );
        let high = clamp_to_system(system, Point { x: 900.0, y: -3.0 });
        assert_eq!(
            hit_test_system(system, high, 0).map(|hit| (hit.bar, hit.beat, hit.string)),
            Some((3, 4, None))
        );
    }

    #[test]
    fn bar_spans_cover_every_bar_of_a_system_without_gaps() {
        let layout = layout();
        let spans = bar_spans(&layout.systems[0]);
        assert_eq!(
            spans.iter().map(|span| span.0).collect::<Vec<_>>(),
            vec![0, 1, 2, 3]
        );
        assert!((spans[0].1 - layout.options.margin).abs() < 1e-9);
        for pair in spans.windows(2) {
            assert!(pair[0].1 < pair[0].2);
            assert!((pair[0].2 - pair[1].1).abs() < 1e-9);
        }
    }

    #[test]
    fn the_playhead_moves_from_column_to_column_and_ends_on_the_barline() {
        let layout = layout();
        let system = &layout.systems[0];
        let columns: Vec<f64> = system
            .columns
            .iter()
            .filter(|column| (column.bar, column.voice) == (0, 0))
            .map(|column| column.x)
            .collect();
        // Bar 1 of the sample is eight eighths.
        let onset = |column: &BeatColumn| Some(column.beat as f64 / 8.0);
        let at = |pos| playhead_x(system, 0, pos, 1.0, onset).expect("on this system");
        assert_eq!(at(0.0), columns[0]);
        assert_eq!(at(0.25), columns[2]);
        assert!((at(0.3125) - (columns[2] + columns[3]) / 2.0).abs() < 1e-9);
        assert_eq!(at(1.0), bar_spans(system)[0].2);
        assert_eq!(playhead_x(system, 9, 0.0, 1.0, onset), None);
    }

    #[test]
    fn selected_beats_of_one_system_share_one_box() {
        let layout = layout();
        let system = &layout.systems[0];
        let bounds = selection_bounds(system, 0, (0, 2), (1, 1)).expect("in system 0");
        let column = |x| column_bounds(x, &system.frame);
        let one = column(column_x(system, 0, 2));
        assert_eq!(bounds.at, one.at);
        assert_eq!(bounds.height, one.height);
        let right = column(column_x(system, 1, 1));
        assert!((bounds.at.x + bounds.width - right.at.x - right.width).abs() < 1e-9);

        assert_eq!(selection_bounds(system, 0, (0, 2), (0, 2)), Some(one));
        assert_eq!(selection_bounds(system, 0, (4, 0), (5, 0)), None);
        // A range that runs on covers the system to its last selected column.
        let rest = selection_bounds(&layout.systems[1], 0, (3, 0), (4, 1)).expect("in system 1");
        assert_eq!(
            rest.at,
            column_bounds(column_x(&layout.systems[1], 4, 0), &layout.systems[1].frame).at
        );
    }

    #[test]
    fn a_click_finds_the_string_on_a_system_whose_tab_moved_down() {
        let layout = crate::stacking_tests::high_note_layout();
        let system = &layout.systems[0];
        let x = column_x(system, 0, 0);
        assert!(system.frame.tab_top > TOP);
        assert_eq!(
            hit(system, x, system.frame.tab_top + 2.0 * TAB_STEP),
            Some((0, 0, Some(3)))
        );
        assert_eq!(
            hit(system, x, system.frame.body - 0.01),
            Some((0, 0, Some(6)))
        );
        let cursor = layout
            .locate_cursor(tabslinger_core::Address {
                track: 0,
                bar: 0,
                voice: 0,
                beat: 0,
                string: Some(3),
            })
            .expect("a cursor on the first beat");
        let line = system.frame.tab_top + 2.0 * TAB_STEP;
        assert!((cursor.fret_box.at.y + cursor.fret_box.height / 2.0 - line).abs() < 1e-9);
        assert!(cursor.column.at.y + cursor.column.height > system.frame.tab_bottom());
    }
}
