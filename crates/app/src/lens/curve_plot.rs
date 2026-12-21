//! The geometry of the curve graph: where a time and pitch are, the drawn line between
//! points and what a pointer position is on.

use rune::Path;
use tabslinger_core::CurvePoint;

pub const PLOT_LEFT: f32 = 36.0;
pub const PLOT_TOP: f32 = 8.0;
pub const PLOT_WIDTH: f32 = 288.0;
pub const PLOT_HEIGHT: f32 = 84.0;
pub const TIME_STEP: f32 = PLOT_WIDTH / 12.0;
/// How near a press must be to take a point, or to add one to the line.
const POINT_REACH: f32 = 11.0;
const LINE_REACH: f32 = 8.0;
const LINE_SAMPLES: u8 = 32;

/// The pitches the graph shows, in quarter tones.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PitchScale {
    pub low: i8,
    pub high: i8,
}

impl PitchScale {
    /// A bend from the fretted pitch up to at least one and a half tones.
    pub fn bend(points: &[CurvePoint]) -> Self {
        let peak = points.iter().map(|point| point.quarter_tones).max();
        Self {
            low: 0,
            high: peak.unwrap_or(0).max(6),
        }
    }

    /// The whammy bar from at least two tones down to one up.
    pub fn whammy(points: &[CurvePoint]) -> Self {
        let pitches = points.iter().map(|point| point.quarter_tones);
        Self {
            low: pitches.clone().min().unwrap_or(0).min(-8),
            high: pitches.max().unwrap_or(0).max(4),
        }
    }

    fn step(self) -> f32 {
        PLOT_HEIGHT / f32::from(i16::from(self.high) - i16::from(self.low))
    }

    pub fn y(self, quarter_tones: i8) -> f32 {
        let above = i16::from(quarter_tones) - i16::from(self.low);
        PLOT_TOP + PLOT_HEIGHT - f32::from(above) * self.step()
    }

    /// Every how many quarter tones a grid line is drawn and named.
    pub fn grid_step(self) -> i8 {
        match i16::from(self.high) - i16::from(self.low) {
            0..=8 => 1,
            9..=16 => 2,
            17..=24 => 4,
            _ => 8,
        }
    }

    /// The pitch at `y`, to the nearest quarter tone; also above and below the graph.
    pub fn pitch_at(self, y: f32) -> i16 {
        let above = (PLOT_TOP + PLOT_HEIGHT - y) / self.step();
        i16::from(self.low) + above.round() as i16
    }
}

pub fn x_of(time: f32) -> f32 {
    PLOT_LEFT + time * TIME_STEP
}

/// The step of twelve nearest to `x`.
pub fn time_at(x: f32) -> i16 {
    ((x - PLOT_LEFT) / TIME_STEP).round() as i16
}

pub fn position(point: CurvePoint, scale: PitchScale) -> [f32; 2] {
    [x_of(f32::from(point.time)), scale.y(point.quarter_tones)]
}

/// A hold and a jump are straight lines.
fn straight(from: [f32; 2], to: [f32; 2]) -> bool {
    from[0] == to[0] || from[1] == to[1]
}

/// The control points of the line from `from` to `to`, in logical points: a bend starts
/// gently and ends steeply, a release the other way around.
fn controls(from: [f32; 2], to: [f32; 2]) -> [[f32; 2]; 4] {
    let [x0, y0] = from;
    let [x1, y1] = to;
    let width = x1 - x0;
    let height = y1 - y0;
    let (first, second) = if straight(from, to) {
        // A third of the way, so that sampling walks the line evenly.
        (
            [x0 + width / 3.0, y0 + height / 3.0],
            [x1 - width / 3.0, y1 - height / 3.0],
        )
    } else if height < 0.0 {
        (
            [x0 + 0.61 * width, y0],
            [x1 - 0.04 * width, y1 - 0.6 * height],
        )
    } else {
        (
            [x0 + 0.04 * width, y0 + 0.6 * height],
            [x0 + 0.39 * width, y1],
        )
    };
    [from, first, second, to]
}

/// The curve through the points at `positions`.
pub fn line(positions: &[[f32; 2]]) -> Path {
    let start = positions.first().copied().unwrap_or_default();
    positions
        .windows(2)
        .fold(Path::new().move_to(start), |path, pair| {
            if straight(pair[0], pair[1]) {
                return path.line_to(pair[1]);
            }
            let [_, first, second, to] = controls(pair[0], pair[1]);
            path.cubic_to(first, second, to)
        })
}

/// What a press on the graph is on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlotHit {
    Point(usize),
    /// On the line, where a new point goes.
    Line {
        time: u8,
        pitch: i8,
    },
}

/// The point or the stretch of line at `at`; None on empty graph.
pub fn hit(points: &[CurvePoint], scale: PitchScale, at: [f32; 2]) -> Option<PlotHit> {
    let positions: Vec<[f32; 2]> = points.iter().map(|&point| position(point, scale)).collect();
    let distance = |to: [f32; 2]| (to[0] - at[0]).hypot(to[1] - at[1]);
    // The last of two points at one place is the one drawn on top.
    let nearest = positions
        .iter()
        .enumerate()
        .rev()
        .min_by(|a, b| distance(*a.1).total_cmp(&distance(*b.1)))?;
    if distance(*nearest.1) <= POINT_REACH {
        return Some(PlotHit::Point(nearest.0));
    }
    let on_line = positions.windows(2).any(|pair| {
        let corners = controls(pair[0], pair[1]);
        (0..=LINE_SAMPLES).any(|sample| {
            let t = f32::from(sample) / f32::from(LINE_SAMPLES);
            distance(bezier(corners, t)) <= LINE_REACH
        })
    });
    on_line.then(|| PlotHit::Line {
        time: time_at(at[0]).clamp(0, 12) as u8,
        pitch: scale
            .pitch_at(at[1])
            .clamp(i16::from(scale.low), i16::from(scale.high)) as i8,
    })
}

fn bezier(corners: [[f32; 2]; 4], t: f32) -> [f32; 2] {
    let u = 1.0 - t;
    let weights = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
    [0, 1].map(|axis| {
        corners
            .iter()
            .zip(weights)
            .map(|(corner, weight)| corner[axis] * weight)
            .sum()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tabslinger_core::BendCurve;

    fn release() -> (BendCurve, PitchScale) {
        let bend = BendCurve::bend_release();
        (bend, PitchScale::bend(bend.points()))
    }

    #[test]
    fn a_press_takes_a_point_or_the_line_between_two() {
        let (bend, scale) = release();
        let top = position(bend.points()[2], scale);
        assert_eq!(top, [228.0, 36.0]);
        assert_eq!(
            hit(bend.points(), scale, [top[0] + 4.0, top[1] - 4.0]),
            Some(PlotHit::Point(2))
        );
        // The middle of the hold.
        assert_eq!(
            hit(bend.points(), scale, [180.0, 38.0]),
            Some(PlotHit::Line { time: 6, pitch: 4 })
        );
        assert_eq!(hit(bend.points(), scale, [180.0, 80.0]), None);
    }

    #[test]
    fn the_scale_grows_with_the_curve_and_reads_back() {
        let (_, scale) = release();
        assert_eq!((scale.low, scale.high), (0, 6));
        assert_eq!(scale.pitch_at(scale.y(5)), 5);
        assert_eq!(scale.pitch_at(PLOT_TOP - 28.0), 8, "above the graph");
        let tall = PitchScale::bend(&[CurvePoint {
            time: 0,
            quarter_tones: 12,
        }]);
        assert_eq!((tall.high, tall.grid_step()), (12, 2));
    }
}
