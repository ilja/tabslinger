//! Filled shapes for slurs, parentheses and arrow heads.

use crate::draw_item::Point;
use crate::ink::cubic;

/// Samples along each side of a tapered curve.
const SAMPLES: u8 = 12;

/// A curve from `from` to `to` that is thin at its ends and `middle` thick halfway. It bulges
/// `bulge` away from the straight line: up for a positive bulge on a line that runs right,
/// right for a positive bulge on a line that runs down.
pub(crate) fn tapered(from: Point, to: Point, bulge: f64, ends: f64, middle: f64) -> Vec<Point> {
    let length = (to.x - from.x).hypot(to.y - from.y).max(f64::EPSILON);
    let normal = Point {
        x: (to.y - from.y) / length,
        y: (from.x - to.x) / length,
    };
    // A cubic with both controls `height` away reaches three quarters of that.
    let height = bulge / 0.75;
    let control = |share: f64| Point {
        x: from.x + (to.x - from.x) * share + normal.x * height,
        y: from.y + (to.y - from.y) * share + normal.y * height,
    };
    let spine = [from, control(0.25), control(0.75), to];
    let side = |sign: f64| {
        (0..=SAMPLES).map(move |step| {
            let t = f64::from(step) / f64::from(SAMPLES);
            let half = (ends + (middle - ends) * 4.0 * t * (1.0 - t)) / 2.0;
            let point = cubic(spine, t);
            Point {
                x: point.x + normal.x * sign * half,
                y: point.y + normal.y * sign * half,
            }
        })
    };
    side(1.0).chain(side(-1.0).rev()).collect()
}

/// An arrow head with its tip at `tip`, pointing up or down.
pub(crate) fn arrow_head(tip: Point, upward: bool) -> Vec<Point> {
    const LENGTH: f64 = 0.8;
    const HALF_WIDTH: f64 = 0.36;
    let back = if upward { LENGTH } else { -LENGTH };
    vec![
        tip,
        Point {
            x: tip.x + HALF_WIDTH,
            y: tip.y + back,
        },
        Point {
            x: tip.x - HALF_WIDTH,
            y: tip.y + back,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_positive_bulge_lifts_a_curve_that_runs_right() {
        let from = Point { x: 0.0, y: 10.0 };
        let to = Point { x: 4.0, y: 10.0 };
        let outline = tapered(from, to, 1.0, 0.1, 0.2);
        assert_eq!(outline.len(), 26);
        let top = outline
            .iter()
            .map(|point| point.y)
            .fold(f64::INFINITY, f64::min);
        assert!((top - (10.0 - 1.1)).abs() < 1e-9, "{top}");
    }
}
