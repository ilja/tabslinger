//! A pitch curve while it is being edited: points are moved, added and removed, and the
//! curve rules hold after every step.

use crate::{Curve, CurvePoint};

const END_TIME: u8 = 12;

/// Which way a stretch between two points goes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SegmentKind {
    Rise,
    Hold,
    Fall,
}

/// The stretch from point `first` to the next point, when it lasts some time.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CurveSegment {
    pub first: usize,
    pub from: CurvePoint,
    pub to: CurvePoint,
    pub kind: SegmentKind,
}

/// The points of one curve, and the point the keys act on.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CurveDraft {
    points: Vec<CurvePoint>,
    /// Lowest and highest pitch in quarter tones.
    range: (i8, i8),
    selected: usize,
}

impl CurveDraft {
    pub fn of<const MIN: i8, const MAX: i8>(curve: Curve<MIN, MAX>) -> Self {
        let points = curve.points().to_vec();
        let selected = peak_of(&points);
        Self {
            points,
            range: (MIN, MAX),
            selected,
        }
    }

    pub fn points(&self) -> &[CurvePoint] {
        &self.points
    }

    pub fn range(&self) -> (i8, i8) {
        self.range
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    /// The curve as a command takes it.
    pub fn curve<const MIN: i8, const MAX: i8>(&self) -> Curve<MIN, MAX> {
        Curve::new(&self.points).expect("a draft keeps the curve rules")
    }

    pub fn select(&mut self, index: usize) {
        self.selected = index.min(self.points.len() - 1);
    }

    /// Tab: the next point, or with `back` the one before, going around.
    pub fn select_next(&mut self, back: bool) {
        let count = self.points.len();
        let step = if back { count - 1 } else { 1 };
        self.selected = (self.selected + step) % count;
    }

    /// Put point `index` as near to `time` and `pitch` as its neighbours and the range let it.
    pub fn move_point(&mut self, index: usize, time: i16, pitch: i16) {
        let (early, late) = self.times_open_to(index, index);
        let (low, high) = self.range;
        let point = &mut self.points[index];
        point.time = time.clamp(i16::from(early), i16::from(late)) as u8;
        point.quarter_tones = pitch.clamp(i16::from(low), i16::from(high)) as i8;
        self.selected = index;
    }

    /// The arrow keys: move the selected point by steps.
    pub fn nudge(&mut self, time: i16, pitch: i16) {
        let point = self.points[self.selected];
        self.move_point(
            self.selected,
            i16::from(point.time) + time,
            i16::from(point.quarter_tones) + pitch,
        );
    }

    /// Put a new point on the curve and select it; false when there is no room for it.
    pub fn add_point(&mut self, time: u8, pitch: i8) -> bool {
        let after = self.points.partition_point(|point| point.time <= time);
        let index = after.min(self.points.len() - 1);
        let mut points = self.points.clone();
        points.insert(
            index,
            CurvePoint {
                time,
                quarter_tones: pitch.clamp(self.range.0, self.range.1),
            },
        );
        self.accept(points, index)
    }

    /// Remove the selected point; false when the curve needs it.
    pub fn delete_selected(&mut self) -> bool {
        let mut points = self.points.clone();
        points.remove(self.selected);
        let selected = self.selected.min(points.len().saturating_sub(1));
        self.accept(points, selected)
    }

    /// The stretches that last some time, in order.
    pub fn segments(&self) -> Vec<CurveSegment> {
        self.points
            .windows(2)
            .enumerate()
            .filter(|(_, pair)| pair[0].time < pair[1].time)
            .map(|(first, pair)| CurveSegment {
                first,
                from: pair[0],
                to: pair[1],
                kind: match pair[0].quarter_tones.cmp(&pair[1].quarter_tones) {
                    std::cmp::Ordering::Less => SegmentKind::Rise,
                    std::cmp::Ordering::Equal => SegmentKind::Hold,
                    std::cmp::Ordering::Greater => SegmentKind::Fall,
                },
            })
            .collect()
    }

    /// The stretch the keys move: the one that starts at the selected point, else the one
    /// that ends there.
    pub fn selected_segment(&self) -> usize {
        self.selected.min(self.points.len() - 2)
    }

    /// Move the stretch from point `first` in time, as far as its neighbours let it. The
    /// curve's own two ends stay where they are.
    pub fn move_segment(&mut self, first: usize, time: i16) {
        let last = self.points.len() - 1;
        let from = first.max(1);
        let to = (first + 1).min(last - 1);
        if from > to {
            return;
        }
        let (early, late) = self.times_open_to(from, to);
        let lowest = i16::from(early) - i16::from(self.points[from].time);
        let highest = i16::from(late) - i16::from(self.points[to].time);
        let step = time.clamp(lowest.min(0), highest.max(0));
        let mut points = self.points.clone();
        for point in &mut points[from..=to] {
            point.time = (i16::from(point.time) + step) as u8;
        }
        // Both points of a jump moving onto a third one is no curve: they stay.
        self.accept(points, self.selected);
    }

    /// The earliest time for point `from` and the latest for point `to`, when the points
    /// from `from` to `to` move together.
    fn times_open_to(&self, from: usize, to: usize) -> (u8, u8) {
        let points = &self.points;
        let early = match from.checked_sub(1) {
            None => 0,
            Some(before) => {
                let time = points[before].time;
                let pair = before > 0 && points[before - 1].time == time;
                time + u8::from(pair)
            }
        };
        let late = match points.get(to + 1) {
            None => END_TIME,
            Some(after) => {
                let pair = points
                    .get(to + 2)
                    .is_some_and(|next| next.time == after.time);
                after.time - u8::from(pair)
            }
        };
        let first = from == 0;
        let last = to == points.len() - 1;
        let late = if first { 0 } else { late };
        let early = if last { END_TIME } else { early };
        (early, late)
    }

    /// Take `points` when they are a curve within this draft's range.
    fn accept(&mut self, points: Vec<CurvePoint>, selected: usize) -> bool {
        let valid = Curve::<{ i8::MIN }, { i8::MAX }>::new(&points).is_ok();
        if valid {
            self.points = points;
            self.selected = selected;
        }
        valid
    }
}

/// The first point of the highest or deepest pitch, where editing usually starts.
fn peak_of(points: &[CurvePoint]) -> usize {
    let far = points
        .iter()
        .map(|point| point.quarter_tones.unsigned_abs())
        .max()
        .unwrap_or(0);
    points
        .iter()
        .rposition(|point| point.quarter_tones.unsigned_abs() == far)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BendCurve, WhammyCurve};

    fn draft(curve: BendCurve) -> CurveDraft {
        CurveDraft::of(curve)
    }

    fn shape(draft: &CurveDraft) -> Vec<(u8, i8)> {
        draft
            .points()
            .iter()
            .map(|point| (point.time, point.quarter_tones))
            .collect()
    }

    #[test]
    fn a_point_stays_between_its_neighbours_and_in_range() {
        let mut bend = draft(BendCurve::bend_release());
        bend.move_point(1, -3, 20);
        assert_eq!(shape(&bend), [(0, 0), (0, 12), (8, 4), (12, 0)]);
        bend.move_point(1, 11, -2);
        assert_eq!(shape(&bend), [(0, 0), (8, 0), (8, 4), (12, 0)]);
        // Two points at one time make a jump; a third never joins them.
        bend.move_point(3, 3, 6);
        assert_eq!(shape(&bend)[3], (12, 6), "the last point stays at the end");
        bend.move_point(0, 5, 2);
        assert_eq!(
            shape(&bend)[0],
            (0, 2),
            "the first point stays at the start"
        );
        assert!(BendCurve::new(bend.points()).is_ok());
    }

    #[test]
    fn a_third_point_cannot_share_a_time() {
        let mut bend = draft(BendCurve::bend_release());
        bend.move_point(1, 8, 4);
        bend.move_point(3, 12, 0);
        bend.move_point(0, 0, 0);
        assert!(bend.add_point(10, 3));
        bend.move_point(3, 8, 3);
        assert_eq!(shape(&bend)[3], (9, 3));
    }

    #[test]
    fn points_are_added_in_time_order_and_only_spare_points_leave() {
        let mut bend = draft(BendCurve::full());
        assert!(bend.add_point(3, 1));
        assert_eq!(shape(&bend), [(0, 0), (3, 1), (6, 4), (12, 4)]);
        assert_eq!(bend.selected(), 1);
        assert!(bend.add_point(12, 2), "a jump at the end");
        assert_eq!(shape(&bend)[3..], [(12, 2), (12, 4)]);
        assert!(!bend.add_point(12, 6), "no third point at one time");
        bend.select(1);
        assert!(bend.delete_selected());
        assert_eq!(shape(&bend)[1], (6, 4));
        bend.select(0);
        assert!(!bend.delete_selected(), "the start is needed");
    }

    #[test]
    fn tab_goes_around_the_points() {
        let mut bend = draft(BendCurve::bend_release());
        assert_eq!(bend.selected(), 2, "the end of the hold");
        bend.select_next(false);
        bend.select_next(false);
        assert_eq!(bend.selected(), 0);
        bend.select_next(true);
        assert_eq!(bend.selected(), 3);
        assert_eq!(bend.selected_segment(), 2);
    }

    #[test]
    fn a_whole_stretch_moves_in_time() {
        let mut bend = draft(BendCurve::bend_release());
        assert_eq!(
            bend.segments()
                .iter()
                .map(|segment| segment.kind)
                .collect::<Vec<_>>(),
            [SegmentKind::Rise, SegmentKind::Hold, SegmentKind::Fall]
        );
        bend.move_segment(1, 2);
        assert_eq!(shape(&bend), [(0, 0), (6, 4), (10, 4), (12, 0)]);
        bend.move_segment(1, 9);
        assert_eq!(shape(&bend), [(0, 0), (8, 4), (12, 4), (12, 0)]);
        // The rise starts at the note's start, so only its top moves.
        bend.move_segment(0, -3);
        assert_eq!(shape(&bend), [(0, 0), (5, 4), (12, 4), (12, 0)]);
        bend.move_segment(2, -12);
        assert_eq!(shape(&bend), [(0, 0), (5, 4), (5, 4), (12, 0)]);
    }

    #[test]
    fn moving_the_stretch_of_a_jump_never_puts_three_points_at_one_time() {
        let points =
            [(0, 0), (4, 0), (8, 4), (8, 8), (12, 8)].map(|(time, quarter_tones)| CurvePoint {
                time,
                quarter_tones,
            });
        let mut bend = draft(BendCurve::new(&points).expect("a jump"));
        bend.select(2);
        for _ in 0..8 {
            bend.move_segment(bend.selected_segment(), -1);
            assert!(BendCurve::new(bend.points()).is_ok(), "{:?}", shape(&bend));
        }
    }

    #[test]
    fn a_whammy_draft_takes_the_whammy_range() {
        let mut dive = CurveDraft::of(WhammyCurve::dive());
        dive.nudge(0, -40);
        assert_eq!(dive.points()[dive.selected()].quarter_tones, -24);
        assert_eq!(dive.curve::<-24, 12>().points(), dive.points());
    }
}
