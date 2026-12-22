//! Swing: where a written position of a bar sounds.
//!
//! Pairs of the swung note count from the start of the bar, and only a pair that lies wholly
//! inside the bar swings, so the lone last eighth of 5/8 stays straight. A meter that already
//! groups the swung note in threes (6/8, 9/8, 12/8 for eighths) is not swung. In a swung pair
//! the off-beat sounds at two thirds: the first half is stretched by 4/3 and the second
//! squeezed by 2/3, so shorter notes scale along and a beat that crosses pairs starts and ends
//! where those positions sound.

use std::collections::BTreeSet;

use tabslinger_core::{Fraction, Swing, TimeSignature, Voice};

/// The swung pairs of one bar.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SwingGrid {
    pair: Fraction,
    pairs: i128,
}

impl SwingGrid {
    /// None when nothing swings in a bar of this meter and `length`.
    pub(crate) fn of(swing: Swing, meter: TimeSignature, length: Fraction) -> Option<Self> {
        let unit = match swing {
            Swing::Straight => return None,
            Swing::Eighths => 8,
            Swing::Sixteenths => 16,
        };
        if i64::from(meter.denominator) == unit && meter.numerator.is_multiple_of(3) {
            return None;
        }
        let pair = Fraction::new(2, unit);
        let pairs = whole_parts(length / pair);
        (pairs > 0).then_some(Self { pair, pairs })
    }

    /// The index of the pair that `pos` is in; None outside the swung pairs.
    pub(crate) fn pair_of(self, pos: Fraction) -> Option<i128> {
        let pair = whole_parts(pos / self.pair);
        (0..self.pairs).contains(&pair).then_some(pair)
    }

    /// The first position of pair `pair` and the first after it.
    pub(crate) fn bounds(self, pair: i128) -> (Fraction, Fraction) {
        let index = Fraction::new(i64::try_from(pair).expect("a pair of one bar"), 1);
        let start = self.pair * index;
        (start, start + self.pair)
    }

    /// Where the written position `pos` sounds.
    pub(crate) fn sounding(self, pos: Fraction) -> Fraction {
        let Some(pair) = self.pair_of(pos) else {
            return pos;
        };
        let (start, _) = self.bounds(pair);
        let unit = self.pair / Fraction::new(2, 1);
        let into = pos - start;
        let long = Fraction::new(4, 3);
        let swung = if into <= unit {
            into * long
        } else {
            unit * long + (into - unit) * Fraction::new(2, 3)
        };
        start + swung
    }

    /// [`Self::sounding`] for a position between two written ones.
    pub(crate) fn sounding_f64(self, pos: f64) -> f64 {
        self.warp(pos, |unit, into| {
            if into <= unit {
                into * 4.0 / 3.0
            } else {
                unit * 4.0 / 3.0 + (into - unit) * 2.0 / 3.0
            }
        })
    }

    /// The written position that sounds at `pos`.
    pub(crate) fn written_f64(self, pos: f64) -> f64 {
        self.warp(pos, |unit, into| {
            let off = unit * 4.0 / 3.0;
            if into <= off {
                into * 3.0 / 4.0
            } else {
                unit + (into - off) * 3.0 / 2.0
            }
        })
    }

    fn warp(self, pos: f64, within: impl Fn(f64, f64) -> f64) -> f64 {
        let pair = self.pair.as_f64();
        let index = (pos / pair).floor();
        if index < 0.0 || index >= self.pairs as f64 {
            return pos;
        }
        let start = index * pair;
        start + within(pair / 2.0, pos - start)
    }

    /// The pairs in which `voice` has a tuplet; it plays those as written.
    pub(crate) fn tuplet_pairs(self, voice: &Voice) -> BTreeSet<i128> {
        let mut pairs = BTreeSet::new();
        let mut pos = Fraction::ZERO;
        for beat in &voice.beats {
            let end = pos + beat.duration.length();
            if !beat.duration.tuplets.is_empty() {
                pairs.extend((0..self.pairs).filter(|&pair| {
                    let (from, to) = self.bounds(pair);
                    pos < to && from < end
                }));
            }
            pos = end;
        }
        pairs
    }
}

/// How many whole times `value` holds one, rounded down.
fn whole_parts(value: Fraction) -> i128 {
    value.numer().div_euclid(value.denom())
}
