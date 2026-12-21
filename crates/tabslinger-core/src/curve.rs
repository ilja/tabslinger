//! Pitch curves over the length of a note: bends and whammy bar moves.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A pitch at a moment of the note.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CurvePoint {
    /// Twelfths of the note, 0 to 12.
    pub time: u8,
    /// Quarter tones above the fretted pitch; 4 is a whole tone.
    pub quarter_tones: i8,
}

const fn point(time: u8, quarter_tones: i8) -> CurvePoint {
    CurvePoint {
        time,
        quarter_tones,
    }
}

const MAX_POINTS: usize = 12;
const END_TIME: u8 = 12;

/// Two to twelve points from time 0 to time 12, with pitches `MIN ..= MAX` quarter tones.
/// Times never go back; two points at one time are a jump.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Curve<const MIN: i8, const MAX: i8> {
    points: [CurvePoint; MAX_POINTS],
    len: u8,
}

/// A bend: up to three whole tones above the note.
pub type BendCurve = Curve<0, 12>;
/// A whammy bar move: six whole tones down to three up.
pub type WhammyCurve = Curve<-24, 12>;

#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum CurveError {
    #[error("a curve has 2 to 12 points")]
    PointCount,
    #[error("a curve starts at time 0 and ends at time 12")]
    Ends,
    #[error("curve times never go back, and at most two points share a time")]
    Order,
    #[error("a pitch of this curve is out of range")]
    Pitch,
}

impl<const MIN: i8, const MAX: i8> Curve<MIN, MAX> {
    pub fn new(points: &[CurvePoint]) -> Result<Self, CurveError> {
        if !(2..=MAX_POINTS).contains(&points.len()) {
            return Err(CurveError::PointCount);
        }
        if points[0].time != 0 || points[points.len() - 1].time != END_TIME {
            return Err(CurveError::Ends);
        }
        let goes_back = points.windows(2).any(|pair| pair[1].time < pair[0].time);
        let crowded = points.windows(3).any(|trio| trio[0].time == trio[2].time);
        if goes_back || crowded {
            return Err(CurveError::Order);
        }
        if points
            .iter()
            .any(|point| !(MIN..=MAX).contains(&point.quarter_tones))
        {
            return Err(CurveError::Pitch);
        }
        Ok(Self::of(points))
    }

    /// `points` already follow the rules.
    fn of(points: &[CurvePoint]) -> Self {
        let mut curve = Self {
            points: [CurvePoint::default(); MAX_POINTS],
            len: u8::try_from(points.len()).expect("a curve holds few points"),
        };
        curve.points[..points.len()].copy_from_slice(points);
        curve
    }

    pub fn points(&self) -> &[CurvePoint] {
        &self.points[..usize::from(self.len)]
    }
}

/// The bends a lens starts from.
impl BendCurve {
    pub fn full() -> Self {
        Self::of(&[point(0, 0), point(6, 4), point(12, 4)])
    }

    pub fn half() -> Self {
        Self::of(&[point(0, 0), point(6, 2), point(12, 2)])
    }

    pub fn bend_release() -> Self {
        Self::of(&[point(0, 0), point(4, 4), point(8, 4), point(12, 0)])
    }

    pub fn pre_bend() -> Self {
        Self::of(&[point(0, 4), point(12, 4)])
    }

    pub fn pre_bend_release() -> Self {
        Self::of(&[point(0, 4), point(4, 4), point(8, 0), point(12, 0)])
    }
}

/// The whammy bar moves a lens starts from.
impl WhammyCurve {
    pub fn dip() -> Self {
        Self::of(&[point(0, 0), point(6, -4), point(12, 0)])
    }

    pub fn dive() -> Self {
        Self::of(&[point(0, 0), point(9, -8), point(12, -8)])
    }

    pub fn dive_return() -> Self {
        Self::of(&[point(0, 0), point(4, -8), point(8, -8), point(12, 0)])
    }

    pub fn pre_dive() -> Self {
        Self::of(&[point(0, -8), point(12, -8)])
    }

    pub fn pre_dive_return() -> Self {
        Self::of(&[point(0, -8), point(4, -8), point(8, 0), point(12, 0)])
    }
}

impl<const MIN: i8, const MAX: i8> Serialize for Curve<MIN, MAX> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.points())
    }
}

impl<'de, const MIN: i8, const MAX: i8> Deserialize<'de> for Curve<MIN, MAX> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let points = Vec::<CurvePoint>::deserialize(deserializer)?;
        Self::new(&points).map_err(serde::de::Error::custom)
    }
}

impl<const MIN: i8, const MAX: i8> JsonSchema for Curve<MIN, MAX> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "Curve".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "array",
            "minItems": 2,
            "maxItems": MAX_POINTS,
            "description": "Points from time 0 to time 12 (twelfths of the note). Two points at one time are a jump.",
            "items": {
                "type": "object",
                "properties": {
                    "time": {"type": "integer", "minimum": 0, "maximum": END_TIME},
                    "quarter_tones": {"type": "integer", "minimum": MIN, "maximum": MAX}
                },
                "required": ["time", "quarter_tones"],
                "additionalProperties": false
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn curve(points: &[(u8, i8)]) -> Result<BendCurve, CurveError> {
        let points: Vec<CurvePoint> = points
            .iter()
            .map(|&(time, quarter_tones)| point(time, quarter_tones))
            .collect();
        BendCurve::new(&points)
    }

    #[test]
    fn a_curve_runs_from_time_0_to_12_with_pitches_in_range() {
        assert!(curve(&[(0, 0), (6, 0), (6, 4), (12, 12)]).is_ok());
        assert_eq!(curve(&[(0, 0)]), Err(CurveError::PointCount));
        assert_eq!(curve(&[(0, 0); 13]), Err(CurveError::PointCount));
        assert_eq!(curve(&[(1, 0), (12, 0)]), Err(CurveError::Ends));
        assert_eq!(curve(&[(0, 0), (11, 0)]), Err(CurveError::Ends));
        assert_eq!(
            curve(&[(0, 0), (6, 0), (5, 0), (12, 0)]),
            Err(CurveError::Order)
        );
        assert_eq!(
            curve(&[(0, 0), (6, 0), (6, 2), (6, 4), (12, 0)]),
            Err(CurveError::Order)
        );
        assert_eq!(curve(&[(0, -1), (12, 0)]), Err(CurveError::Pitch));
        assert_eq!(curve(&[(0, 13), (12, 0)]), Err(CurveError::Pitch));
        assert!(WhammyCurve::new(&[point(0, -24), point(12, 12)]).is_ok());
        assert!(WhammyCurve::new(&[point(0, -25), point(12, 0)]).is_err());
    }

    #[test]
    fn every_preset_follows_the_rules() {
        for bend in [
            BendCurve::full(),
            BendCurve::half(),
            BendCurve::bend_release(),
            BendCurve::pre_bend(),
            BendCurve::pre_bend_release(),
        ] {
            assert_eq!(BendCurve::new(bend.points()), Ok(bend));
        }
        for whammy in [
            WhammyCurve::dip(),
            WhammyCurve::dive(),
            WhammyCurve::dive_return(),
            WhammyCurve::pre_dive(),
            WhammyCurve::pre_dive_return(),
        ] {
            assert_eq!(WhammyCurve::new(whammy.points()), Ok(whammy));
        }
    }
}
