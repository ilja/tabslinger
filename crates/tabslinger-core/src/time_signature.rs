//! The written meter of a bar.

use crate::Fraction;

/// A time signature as written. 4/4 and 2/2 last equally long but stay distinct.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub const COMMON: Self = Self {
        numerator: 4,
        denominator: 4,
    };

    /// The length of a full bar.
    pub fn length(self) -> Fraction {
        Fraction::new(self.numerator.into(), self.denominator.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_time_lasts_a_whole_note() {
        assert_eq!(TimeSignature::COMMON.length(), Fraction::new(1, 1));
    }

    #[test]
    fn written_meter_stays_distinct() {
        let cut_time = TimeSignature {
            numerator: 2,
            denominator: 2,
        };
        assert_ne!(TimeSignature::COMMON, cut_time);
        assert_eq!(TimeSignature::COMMON.length(), cut_time.length());
    }

    #[test]
    fn seven_eight_lasts_seven_eighths() {
        let meter = TimeSignature {
            numerator: 7,
            denominator: 8,
        };
        assert_eq!(meter.length(), Fraction::new(7, 8));
    }
}
