//! How loud each beat is, from the dynamics and hairpins in score order, so a repeated bar and
//! a start in the middle sound as written.

use std::collections::BTreeMap;
use std::ops::Bound;

use tabslinger_core::{Fraction, Hairpin, Track};

use crate::feel::{DYNAMIC_VELOCITY, HAIRPIN_STEPS};

/// Where the dynamics of a track change. Levels count the steps from ppp (0) to fff (7).
pub struct Loudness {
    /// Start of each bar in whole notes from the start of the score.
    bar_starts: Vec<Fraction>,
    /// The level from each position on: the dynamics written, and where each hairpin arrived.
    steps: BTreeMap<Fraction, f64>,
    /// In the order of their starts, each with the latest end of it and those before.
    wedges: Vec<(Wedge, Fraction)>,
}

#[derive(Clone, Copy)]
struct Wedge {
    from: Fraction,
    to: Fraction,
    levels: (f64, f64),
}

/// The level of a track without any dynamic: mf.
const PLAIN_LEVEL: f64 = 4.0;

impl Loudness {
    pub fn of(track: &Track) -> Self {
        let mut bar_starts = Vec::with_capacity(track.bars.len());
        let mut at = Fraction::ZERO;
        let mut steps = BTreeMap::new();
        let mut hairpins: Vec<(Fraction, Fraction, Hairpin)> = Vec::new();
        // The wedge of each direction that ends at a position.
        let mut ending: BTreeMap<(Fraction, bool), usize> = BTreeMap::new();
        for bar in &track.bars {
            bar_starts.push(at);
            let mut length = Fraction::ZERO;
            for voice in &bar.voices {
                let mut pos = at;
                for beat in &voice.beats {
                    let end = pos + beat.duration.length();
                    if let Some(dynamic) = beat.marks.dynamic {
                        steps.insert(pos, level_of(dynamic));
                    }
                    if let Some(hairpin) = beat.marks.hairpin {
                        // Neighbouring beats with the same hairpin are one wedge.
                        let louder = hairpin == Hairpin::Crescendo;
                        let index = ending.remove(&(pos, louder)).unwrap_or_else(|| {
                            hairpins.push((pos, end, hairpin));
                            hairpins.len() - 1
                        });
                        hairpins[index].1 = end;
                        ending.entry((end, louder)).or_insert(index);
                    }
                    pos = end;
                }
                length = length.max(pos - at);
            }
            at = at + length;
        }
        hairpins.sort_by_key(|wedge| wedge.0);
        let mut loudness = Self {
            bar_starts,
            steps,
            wedges: Vec::new(),
        };
        for (from, to, hairpin) in hairpins {
            loudness.add_wedge(from, to, hairpin);
        }
        loudness
    }

    /// The velocity of a plain note at `pos` of bar `bar`.
    pub fn velocity(&self, bar: usize, pos: Fraction) -> f64 {
        let level = self.level(self.bar_starts[bar] + pos).clamp(0.0, 7.0);
        let below = level.floor() as usize;
        let above = level.ceil() as usize;
        let (low, high) = (DYNAMIC_VELOCITY[below].1, DYNAMIC_VELOCITY[above].1);
        low + (high - low) * (level - level.floor())
    }

    fn level(&self, at: Fraction) -> f64 {
        let begun = self.wedges.partition_point(|(wedge, _)| wedge.from <= at);
        let wedge = self.wedges[..begun]
            .iter()
            .rev()
            .take_while(|&&(_, latest_end)| at < latest_end)
            .find(|(wedge, _)| at < wedge.to);
        if let Some((wedge, _)) = wedge {
            let share = (at - wedge.from).as_f64() / (wedge.to - wedge.from).as_f64();
            let (from, to) = wedge.levels;
            return from + (to - from) * share;
        }
        let before = self.steps.range(..=at).next_back();
        before.map_or(PLAIN_LEVEL, |(_, &level)| level)
    }

    /// A wedge goes to the next dynamic when one is written in its direction before it ends,
    /// else two steps.
    fn add_wedge(&mut self, from: Fraction, to: Fraction, hairpin: Hairpin) {
        let direction = match hairpin {
            Hairpin::Crescendo => 1.0,
            Hairpin::Diminuendo => -1.0,
        };
        let start = self.level(from);
        let mut written = self
            .steps
            .range((Bound::Excluded(from), Bound::Included(to)));
        let written = written.find(|&(_, &level)| (level - start) * direction > 0.0);
        let end = written.map_or(start + HAIRPIN_STEPS * direction, |(_, &level)| level);
        let end = end.clamp(0.0, 7.0);
        let latest_end = self.wedges.last().map_or(to, |&(_, latest)| latest.max(to));
        let wedge = Wedge {
            from,
            to,
            levels: (start, end),
        };
        self.wedges.push((wedge, latest_end));
        // The level stays where the wedge arrived, unless a dynamic is written there.
        self.steps.entry(to).or_insert(end);
    }
}

fn level_of(dynamic: tabslinger_core::Dynamic) -> f64 {
    DYNAMIC_VELOCITY
        .iter()
        .position(|&(written, _)| written == dynamic)
        .expect("every dynamic has a velocity") as f64
}
